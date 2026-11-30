#!/usr/bin/env python3
"""Third-party license inventory for NetFix.

Computes the Rust crates that are actually linked into the NetFix binaries on
Windows, macOS and Linux (normal dependencies only: no build-, dev- or
proc-macro crates), collects their license files and writes
``third_party/notices.json`` (schema 1, see ``src/third_party.rs``), which the
app embeds.

    python scripts/third_party.py                 # regenerate third_party/notices.json
    python scripts/third_party.py --check         # CI: fail if the file is stale
    python scripts/third_party.py --text linux THIRD_PARTY_NOTICES.txt

Every mode fails (exit code 1) when a component has no license or a license
expression that does not allow a permissive choice (GPL, LGPL, AGPL, SSPL,
unknown, ...). Standard SPDX texts used as fallbacks live in ``licenses/``.

Python 3.9+, standard library only.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Optional, Set, Tuple

ROOT = Path(__file__).resolve().parents[1]
NOTICES = ROOT / "third_party" / "notices.json"
SPDX_DIR = ROOT / "licenses"
ROOT_PACKAGE = "netfix"
REPOSITORY_URL = "https://github.com/berksemerci/netfix"

PLATFORMS: Dict[str, Tuple[str, ...]] = {
    "windows": ("x86_64-pc-windows-msvc",),
    "macos": ("aarch64-apple-darwin", "x86_64-apple-darwin"),
    "linux": ("x86_64-unknown-linux-gnu",),
}
PLATFORM_ORDER = list(PLATFORMS)

PERMISSIVE = {
    "MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD",
    "Unicode-3.0", "Unicode-DFS-2016", "CC0-1.0", "BSL-1.0", "OFL-1.1", "Ubuntu-font-1.0",
    "LicenseRef-UFL-1.0", "Unlicense",
}
WEAK_COPYLEFT = {"MPL-2.0"}
ALLOWED = PERMISSIVE | WEAK_COPYLEFT
# Allowed "<license> WITH <exception>" pairs.
ALLOWED_EXCEPTIONS = {("Apache-2.0", "LLVM-exception")}
# SPDX ids whose standard text file has another name.
SPDX_FILE_ALIASES = {"LicenseRef-UFL-1.0": "Ubuntu-font-1.0"}

LICENSE_NAME = re.compile(r"(licen[cs]e|copying|notice|ofl|ufl|copyright|authors)", re.I)
FONT_EXT = {".ttf", ".otf", ".woff", ".woff2"}
SKIP_EXT = {
    ".rs", ".toml", ".lock", ".orig", ".json", ".yml", ".yaml", ".py", ".sh", ".ps1", ".c",
    ".h", ".cpp", ".html", ".css", ".js", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".ico",
    ".bin", ".gz", ".zip", ".a", ".lib", ".dll", ".so", ".dylib",
} | FONT_EXT
MAX_TEXT_BYTES = 512 * 1024
COPYLEFT_TEXT = re.compile(r"GNU (LESSER |LIBRARY |AFFERO )?GENERAL PUBLIC LICENSE", re.I)

# Extra information shown next to specific crates.
NOTES = {
    "epaint_default_fonts": (
        "Fonts bundled into the binaries: Ubuntu-Light (Ubuntu Font Licence 1.0), "
        "Noto Emoji (SIL Open Font License 1.1), Hack (MIT; Bitstream Vera license; "
        "DejaVu public domain) and emoji-icon-font / egui-icons (MIT)."
    ),
}

# Signatures used to tell which SPDX licenses a shipped file already covers.
SIGNATURES = [
    ("MIT", r"permission is hereby granted, free of charge"),
    ("MIT-0", r"permission is hereby granted, free of charge"),
    ("Apache-2.0", r"apache license[\s,]+version 2\.0"),
    ("LLVM-exception", r"llvm exceptions to the apache 2\.0 license"),
    ("BSD-2-Clause", r"redistribution and use in source and binary forms"),
    ("BSD-3-Clause", r"neither the name"),
    ("ISC", r"permission to use, copy, modify,? and/or distribute this software"),
    ("0BSD", r"permission to use, copy, modify,? and/or distribute this software"),
    ("Zlib", r"provided ['‘]as-is['’], without any express or implied"),
    ("Unicode-3.0", r"unicode license|unicode, inc\. license agreement"),
    ("Unicode-DFS-2016", r"unicode license|unicode, inc\. license agreement"),
    ("CC0-1.0", r"\bcc0\b|creative commons legal code"),
    ("BSL-1.0", r"boost software license"),
    ("OFL-1.1", r"sil open font license"),
    ("Ubuntu-font-1.0", r"ubuntu font licen[cs]e"),
    ("LicenseRef-UFL-1.0", r"ubuntu font licen[cs]e"),
    ("MPL-2.0", r"mozilla public license,? (version|v\.?) ?2\.0"),
    ("Unlicense", r"this is free and unencumbered software"),
]


class PolicyError(Exception):
    pass


# --------------------------------------------------------------- cargo helpers
def cargo() -> str:
    exe = os.environ.get("CARGO") or shutil.which("cargo")
    if exe:
        return exe
    home = Path.home() / ".cargo" / "bin" / ("cargo.exe" if os.name == "nt" else "cargo")
    if home.is_file():
        return str(home)
    raise SystemExit("error: cargo not found (set CARGO or add it to PATH)")


def run_cargo(*args: str) -> str:
    cmd = [cargo(), *args, "--manifest-path", str(ROOT / "Cargo.toml")]
    res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8")
    if res.returncode != 0:
        sys.stderr.write(res.stderr)
        raise SystemExit(f"error: {' '.join(cmd)} failed")
    return res.stdout


def linked_packages(triple: str) -> Dict[str, dict]:
    """Packages compiled into the shipped binaries for `triple`, keyed by id."""
    meta = json.loads(run_cargo(
        "metadata", "--format-version", "1", "--filter-platform", triple, "--locked"))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"].get("root") or next(
        p["id"] for p in meta["packages"] if p["name"] == ROOT_PACKAGE)

    def proc_macro(pkg: dict) -> bool:
        return any("proc-macro" in t.get("kind", []) for t in pkg.get("targets", []))

    seen: Set[str] = set()
    stack = [root]
    while stack:
        for dep in nodes[stack.pop()].get("deps", []):
            # --filter-platform already dropped edges whose cfg does not apply.
            if not any(k.get("kind") is None for k in dep.get("dep_kinds", [])):
                continue
            pid = dep["pkg"]
            if pid in seen or pid == root or proc_macro(packages[pid]):
                continue
            seen.add(pid)
            stack.append(pid)
    return {pid: packages[pid] for pid in seen}


# ------------------------------------------------------------ SPDX expressions
TOKEN = re.compile(r"\s*(\(|\)|/|[A-Za-z0-9.+:\-]+)")


def tokenize(expr: str) -> List[str]:
    out, pos = [], 0
    expr = expr.strip()
    while pos < len(expr):
        m = TOKEN.match(expr, pos)
        if not m:
            raise PolicyError(f"cannot parse license expression {expr!r}")
        tok = m.group(1)
        out.append("OR" if tok == "/" or tok.lower() == "or" else
                   tok.upper() if tok.lower() in ("and", "with") else tok)
        pos = m.end()
    return out


def parse_expr(expr: str):
    """Parse into a tree: ("or"|"and", [children]) | ("id", name, exception|None)."""
    toks = tokenize(expr)
    pos = 0

    def peek():
        return toks[pos] if pos < len(toks) else None

    def take():
        nonlocal pos
        pos += 1
        return toks[pos - 1]

    def primary():
        tok = take() if peek() is not None else None
        if tok == "(":
            node = or_expr()
            if take() != ")":
                raise PolicyError(f"unbalanced parentheses in {expr!r}")
            return node
        if tok in (None, ")", "AND", "OR", "WITH"):
            raise PolicyError(f"cannot parse license expression {expr!r}")
        ident = tok.rstrip("+")
        if peek() == "WITH":
            take()
            return ("id", ident, take())
        return ("id", ident, None)

    def and_expr():
        items = [primary()]
        while peek() == "AND":
            take()
            items.append(primary())
        return items[0] if len(items) == 1 else ("and", items)

    def or_expr():
        items = [and_expr()]
        while peek() == "OR":
            take()
            items.append(and_expr())
        return items[0] if len(items) == 1 else ("or", items)

    tree = or_expr()
    if pos != len(toks):
        raise PolicyError(f"cannot parse license expression {expr!r}")
    return tree


def allowed(tree, ids: Set[str]) -> bool:
    if tree[0] == "id":
        _, name, exc = tree
        if exc is None:
            return name in ids
        return (name, exc) in ALLOWED_EXCEPTIONS and name in ids
    results = [allowed(child, ids) for child in tree[1]]
    return any(results) if tree[0] == "or" else all(results)


def license_ids(tree) -> List[Tuple[str, Optional[str]]]:
    if tree[0] == "id":
        return [(tree[1], tree[2])]
    return [x for child in tree[1] for x in license_ids(child)]


# --------------------------------------------------------------- license texts
def normalize(text: str) -> str:
    text = text.replace("\r\n", "\n").replace("\r", "\n").lstrip("﻿")
    lines = [line.rstrip() for line in text.split("\n")]
    while lines and not lines[0]:
        lines.pop(0)
    return "\n".join(lines).rstrip() + "\n"


def read_text(path: Path) -> Optional[str]:
    try:
        if path.stat().st_size > MAX_TEXT_BYTES:
            return None
        raw = path.read_bytes()
    except OSError:
        return None
    if b"\0" in raw:
        return None
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("latin-1")


def candidate_files(crate_dir: Path) -> List[Tuple[str, Path]]:
    """License-like files at the crate root and one directory level below."""
    found: List[Tuple[str, Path]] = []

    def textual(p: Path) -> bool:
        return p.is_file() and p.suffix.lower() not in SKIP_EXT

    for entry in sorted(crate_dir.iterdir(), key=lambda p: p.name):
        if textual(entry) and LICENSE_NAME.search(entry.name):
            found.append((entry.name, entry))
        elif entry.is_dir() and entry.name not in ("target", ".git", "src", "tests", "benches",
                                                   "examples"):
            whole_dir = bool(LICENSE_NAME.search(entry.name))  # e.g. licenses/
            fonts = {p.stem for p in entry.iterdir() if p.suffix.lower() in FONT_EXT}
            for sub in sorted(entry.iterdir(), key=lambda p: p.name):
                if not textual(sub):
                    continue
                companion = sub.suffix.lower() == ".txt" and sub.stem in fonts
                if whole_dir or companion or LICENSE_NAME.search(sub.name):
                    found.append((f"{entry.name}/{sub.name}", sub))
    return found


def covered_ids(texts: List[str]) -> Set[str]:
    covered: Set[str] = set()
    for text in texts:
        low = " ".join(text.lower().split())
        for spdx, sig in SIGNATURES:
            if re.search(sig, low):
                covered.add(spdx)
    return covered


def spdx_text(spdx: str) -> str:
    path = SPDX_DIR / f"{SPDX_FILE_ALIASES.get(spdx, spdx)}.txt"
    if not path.is_file():
        raise PolicyError(f"missing standard license text {path.relative_to(ROOT)}")
    return normalize(path.read_text(encoding="utf-8"))


# ------------------------------------------------------------------ inventory
def collect(fetch: bool = True) -> Tuple[dict, List[str]]:
    """Returns (notices document, list of weak-copyleft component descriptions)."""
    if fetch:
        run_cargo("fetch", "--locked")
    by_id: Dict[str, dict] = {}
    platforms: Dict[str, Set[str]] = {}
    for platform, triples in PLATFORMS.items():
        for triple in triples:
            for pid, pkg in linked_packages(triple).items():
                by_id[pid] = pkg
                platforms.setdefault(pid, set()).add(platform)

    problems: List[str] = []
    weak: List[str] = []
    texts: List[str] = []
    text_index: Dict[str, int] = {}
    components = []

    def text_id(text: str) -> int:
        # Texts that differ only in whitespace/line wrapping are the same text.
        key = " ".join(text.split())
        if key not in text_index:
            text_index[key] = len(texts)
            texts.append(text)
        return text_index[key]

    ordered = sorted(by_id.values(), key=lambda p: (p["name"].lower(), p["version"]))
    for pkg in ordered:
        name, version = pkg["name"], pkg["version"]
        crate_dir = Path(pkg["manifest_path"]).parent
        expr = (pkg.get("license") or "").strip()
        files = candidate_files(crate_dir)
        if not expr and pkg.get("license_file"):
            expr = f"LicenseRef-{name}"
            lf = (crate_dir / pkg["license_file"]).resolve()
            if lf.is_file() and all(p.resolve() != lf for _, p in files):
                files.append((Path(pkg["license_file"]).as_posix(), lf))
        label = f"{name} {version}"
        if not expr:
            problems.append(f"{label}: no license declared")
            continue
        try:
            tree = parse_expr(expr)
        except PolicyError as exc:
            problems.append(f"{label}: {exc}")
            continue
        extra_ok = {expr} if expr == f"LicenseRef-{name}" else set()
        if not allowed(tree, ALLOWED | extra_ok):
            problems.append(f"{label}: license {expr!r} is not on the allow list")
            continue
        if not allowed(tree, PERMISSIVE | extra_ok):
            weak.append(f"{label} ({expr})")

        entries: List[Tuple[str, str]] = []
        for title, path in files:
            raw = read_text(path)
            if raw is None or not raw.strip():
                continue
            # A shipped copy of a copyleft alternative NetFix does not use (e.g. the
            # GPL text of an "Apache-2.0 OR GPL-2.0-only" crate) is left out.
            # The policy never allows GPL-family licenses, so such a text is never needed.
            if COPYLEFT_TEXT.search(raw[:2000]):
                continue
            entries.append((title, normalize(raw)))
        have = covered_ids([t for _, t in entries])
        # Standard texts for the (allowed) licenses whose text the crate does not ship.
        # Disallowed alternatives of an OR (e.g. "Apache-2.0 OR GPL-2.0-only") are not
        # the license NetFix uses, so their texts are not added.
        ids = license_ids(tree)
        chosen = [(s, e) for s, e in ids if allowed(("id", s, e), ALLOWED | extra_ok)]
        for spdx, exc in chosen:
            for ident in (spdx, exc):
                if ident is None or ident in have or ident.startswith("LicenseRef-") and \
                        ident not in SPDX_FILE_ALIASES:
                    continue
                try:
                    entries.append((ident, spdx_text(ident)))
                except PolicyError as err:
                    problems.append(f"{label}: {err}")
                have.add(ident)
        if not entries:
            problems.append(f"{label}: no license text found")
            continue

        note = NOTES.get(name, "")
        if len(chosen) < len(ids):
            names = " / ".join(s if e is None else f"{s} WITH {e}" for s, e in chosen)
            note = f"{note} Used under {names}.".strip()
        if not allowed(tree, PERMISSIVE | extra_ok):
            mpl = "MPL-2.0 (file-level copyleft): unmodified; source code at " + (
                pkg.get("repository") or f"https://crates.io/crates/{name}")
            note = f"{note} {mpl}".strip()
        seen_titles: Set[Tuple[str, int]] = set()
        refs = []
        for title, text in entries:
            key = (title, text_id(text))
            if key not in seen_titles:
                seen_titles.add(key)
                refs.append({"title": title, "id": key[1]})
        components.append({
            "name": name,
            "version": version,
            "license": expr,
            "url": pkg.get("repository") or pkg.get("homepage") or
            f"https://crates.io/crates/{name}",
            "platforms": [p for p in PLATFORM_ORDER if p in platforms[pkg["id"]]],
            "note": note,
            "texts": refs,
        })

    if problems:
        raise PolicyError("license policy violations:\n  " + "\n  ".join(problems))
    doc = {
        "schema": 1,
        "generated_by": "scripts/third_party.py",
        "texts": texts,
        "components": components,
    }
    return doc, weak


def dumps(doc: dict) -> str:
    return json.dumps(doc, indent=1, ensure_ascii=False) + "\n"


# ---------------------------------------------------------------- text output
def crate_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^\s*version\s*=\s*"([^"]+)"', text, re.M)
    return m.group(1) if m else "?"


def notices_text(doc: dict, platform: str) -> str:
    """Plain-text notices for one platform (same layout as notices_text() in Rust)."""
    texts = doc["texts"]
    comps = [c for c in doc["components"] if not c.get("platforms") or platform in c["platforms"]]
    comps.sort(key=lambda c: (c["name"].lower(), c["version"]))
    app_license = normalize((ROOT / "LICENSE").read_text(encoding="utf-8")).rstrip()
    bar, thin = "=" * 78, "-" * 78
    out = [f"NetFix {crate_version()} — {REPOSITORY_URL}\n{bar}\n\n{app_license}\n"]
    out.append(f"\n{bar}\nThird-party software ({len(comps)} components, {platform})\n{bar}\n")
    for c in comps:
        out.append(f"\n{c['name']} {c['version']} — {c['license']}\n")
        if c.get("url"):
            out.append(f"{c['url']}\n")
        if c.get("note"):
            out.append(f"{c['note']}\n")
        for t in c.get("texts", []):
            out.append(f"\n--- {t['title']} ---\n{texts[t['id']].rstrip()}\n")
        out.append(f"\n{thin}\n")
    return "".join(out)


def write(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(content)


def summary(doc: dict, weak: List[str]) -> str:
    counts = ", ".join(
        f"{p} {sum(1 for c in doc['components'] if p in c['platforms'])}" for p in PLATFORM_ORDER)
    lines = [f"{len(doc['components'])} components ({counts}), {len(doc['texts'])} distinct texts"]
    if weak:
        lines.append("weak copyleft (MPL-2.0, allowed): " + ", ".join(weak))
    return "\n".join(lines)


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true",
                      help="fail if third_party/notices.json is out of date")
    mode.add_argument("--text", nargs=2, metavar=("PLATFORM", "OUT"),
                      help="write the plain-text notices for windows, macos or linux")
    ap.add_argument("--no-fetch", action="store_true", help="skip `cargo fetch --locked`")
    args = ap.parse_args(argv)

    if args.text:
        platform, out = args.text
        if platform not in PLATFORMS:
            ap.error(f"platform must be one of {', '.join(PLATFORMS)}")
        doc = json.loads(NOTICES.read_text(encoding="utf-8"))
        if doc.get("schema") != 1 or not doc.get("components"):
            print(f"error: {NOTICES.relative_to(ROOT)} is empty or invalid; regenerate it",
                  file=sys.stderr)
            return 1
        write(Path(out), notices_text(doc, platform))
        print(f"wrote {out}")
        return 0

    try:
        doc, weak = collect(fetch=not args.no_fetch)
    except PolicyError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    content = dumps(doc)
    rel = NOTICES.relative_to(ROOT).as_posix()
    if args.check:
        current = NOTICES.read_text(encoding="utf-8") if NOTICES.is_file() else ""
        if current.replace("\r\n", "\n") != content:
            print(f"error: {rel} is out of date; run `python scripts/third_party.py` and commit "
                  "the result", file=sys.stderr)
            return 1
        print(f"{rel} is up to date\n{summary(doc, weak)}")
        return 0
    write(NOTICES, content)
    print(f"wrote {rel} ({len(content.encode('utf-8'))} bytes)\n{summary(doc, weak)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
