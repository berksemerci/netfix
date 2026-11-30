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

License policy (generate and --check fail with a list of all violations):

* A component is used under licenses from ALLOWED only. When its expression has
  alternatives, the license NetFix uses is chosen deterministically (MIT, then
  Apache-2.0, then the first allowed alternative) and recorded in its note.
* An expression that offers a copyleft alternative, uses a LicenseRef-* or any id
  outside ALLOWED needs an entry in EXCEPTIONS (crate, exact expression, license
  used, justification). Stale exceptions fail too.
* A crate without license metadata, or without any license text, always fails.
* Crates that build or link native code must be reviewed in NATIVE_REVIEW.

The Rust standard library and compiler-builtins, which rustc links into every
binary, are added as SYNTHETIC components. Standard license texts used when a
crate does not ship one live in ``licenses/``.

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

# ---------------------------------------------------------------- license policy
# Licenses a component may be used under without further review: the permissive
# ids the current dependency graph needs plus a few standard permissive ones.
# No weak or strong copyleft. Every other id needs an entry in EXCEPTIONS.
ALLOWED = {
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD",
    "Unicode-3.0", "BSL-1.0", "CC0-1.0", "OFL-1.1",
}
# Preference when an expression offers alternatives ("A OR B"): MIT, then
# Apache-2.0, then the first allowed alternative in the order written.
PREFERENCE = ("MIT", "Apache-2.0")
# Copyleft (or otherwise reciprocal) license families. An expression that merely
# offers one of these as an alternative still needs an EXCEPTIONS entry, so a
# reviewer confirms which side NetFix uses.
COPYLEFT_ID = re.compile(
    r"^(A?GPL|LGPL|MPL|EPL|EUPL|CDDL|CPL|OSL|SSPL|CECILL|CC-BY-SA|RPL|QPL|MS-RL|"
    r"Sleepycat|NPL|APSL|Artistic|ODbL)", re.I)

# Explicit, reviewed exceptions. Each entry must match the crate's license
# expression exactly; a stale or unused entry also fails the check.
#   crate: (exact expression, license NetFix uses it under, one-line justification)
EXCEPTIONS: Dict[str, Tuple[str, str, str]] = {
    "self_cell": (
        "Apache-2.0 OR GPL-2.0-only",
        "Apache-2.0",
        "Dual-licensed; NetFix takes the Apache-2.0 option (the GPL text is not shipped).",
    ),
    "epaint_default_fonts": (
        "(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0",
        "MIT AND OFL-1.1 AND Ubuntu-font-1.0",
        "Ubuntu Light is embedded unmodified; the Ubuntu Font Licence 1.0 allows "
        "redistributing unmodified fonts bundled with any software.",
    ),
}

# Crates whose declared license is permissive but that bundle third-party files
# under other licenses which end up (in generated form) in the binaries. Their
# license texts are kept in the notices, including copyleft ones.
#   crate: (finding shown in the note, extra directories whose texts are included)
# Empty on purpose: winit's native Wayland backend was dropped (eframe without
# the "wayland" feature) because it pulled in wayland-protocols-plasma, which
# bundles LGPL-2.1 protocol files. Linux uses X11 (XWayland on Wayland
# desktops). Any crate shipping GPL-family texts fails the check unless listed.
BUNDLED: Dict[str, Tuple[str, Tuple[str, ...]]] = {}

# Crates that build or link native code, after manual review. A crate in the
# linked set that has a `links` key, a cc/cmake/bindgen/pkg-config build
# dependency or ships prebuilt native libraries must be listed here.
#   crate: (feature that would compile bundled C/C++/ObjC sources or None, finding)
NATIVE_REVIEW: Dict[str, Tuple[Optional[str], str]] = {
    "objc-sys": ("unstable-exception",
                 "links the macOS system libobjc; extern/exception.m (crate's own code, MIT) "
                 "is compiled only with the unstable-exception feature"),
    "wayland-backend": ("log",
                        "dlopen()s the system libwayland-client; src/sys/*/log_shim.c (crate's "
                        "own code, MIT) is compiled only with the log feature"),
    "wayland-sys": (None, "pkg-config probe only; with the dlopen feature libwayland is loaded "
                          "at runtime from the system"),
    "x11-dl": (None, "pkg-config probe only; libX11 and friends are dlopen()ed from the system"),
    "smithay-client-toolkit": (None, "pkg-config build dependency unused by default; no native "
                                     "sources"),
    "windows_x86_64_msvc": (None, "ships a generated import library (windows.0.52.0.lib) for "
                                  "Windows system DLLs; covered by the crate's MIT OR Apache-2.0"),
}
NATIVE_BUILD_DEPS = {"cc", "cmake", "bindgen", "pkg-config", "vcpkg", "nasm-rs", "autotools"}
NATIVE_SOURCE_EXT = {".c", ".cc", ".cpp", ".cxx", ".m", ".mm", ".s", ".asm"}
NATIVE_LIB_EXT = {".a", ".lib", ".so", ".dylib", ".dll", ".o", ".obj"}

LICENSE_NAME = re.compile(r"(licen[cs]e|copying|notice|ofl|ufl|copyright|authors)", re.I)
FONT_EXT = {".ttf", ".otf", ".woff", ".woff2"}
SKIP_EXT = {
    ".rs", ".toml", ".lock", ".orig", ".json", ".yml", ".yaml", ".py", ".sh", ".ps1", ".c",
    ".h", ".cpp", ".html", ".css", ".js", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".ico",
    ".bin", ".gz", ".zip", ".a", ".lib", ".dll", ".so", ".dylib",
} | FONT_EXT
MAX_TEXT_BYTES = 512 * 1024
# A shipped GPL-family text is left out only when it belongs to the copyleft
# alternative an EXCEPTIONS entry declines (e.g. self_cell's GPL text). Anywhere
# else it means the crate bundles copyleft material: the check fails unless the
# crate is reviewed in BUNDLED, and then the text is kept in the notices.
COPYLEFT_TEXT = re.compile(r"GNU (LESSER |LIBRARY |AFFERO )?GENERAL PUBLIC LICENSE", re.I)

# Extra information shown next to specific crates.
NOTES = {
    "epaint_default_fonts": (
        "Fonts bundled into the binaries: Ubuntu-Light (Ubuntu Font Licence 1.0), "
        "Noto Emoji (SIL Open Font License 1.1), Hack (MIT; Bitstream Vera license; "
        "DejaVu public domain) and emoji-icon-font / egui-icons (MIT)."
    ),
}

# Code rustc links statically into every binary that `cargo metadata` does not
# list. Kept version-less so --check does not depend on the local toolchain.
RUST_URL = "https://github.com/rust-lang/rust"
SYNTHETIC = [
    {
        "name": "Rust standard library (std, core, alloc, …)",
        "version": "stable toolchain",
        "license": "MIT OR Apache-2.0",
        "url": RUST_URL,
        "note": "Linked statically into every Rust binary by rustc (not listed by cargo "
                "metadata), including the standard library's internal copies of crates such as "
                "hashbrown, libc, cfg-if, memchr, miniz_oxide, adler2, addr2line, gimli, object, "
                "rustc-demangle, std_detect, unwind and windows-link, depending on the target "
                "(all MIT-compatible: MIT OR Apache-2.0, Unlicense OR MIT, 0BSD OR MIT OR "
                "Apache-2.0).",
        "texts": [("LICENSE-MIT", "MIT"), ("LICENSE-APACHE", "Apache-2.0")],
    },
    {
        "name": "compiler-builtins (incl. portions of LLVM compiler-rt)",
        "version": "stable toolchain",
        "license": "MIT OR Apache-2.0",
        "url": RUST_URL,
        "note": "Low-level compiler intrinsics linked statically by rustc. Portions ported "
                "from LLVM compiler-rt are licensed Apache-2.0 WITH LLVM-exception (text "
                "included); the bundled libm port is MIT.",
        "texts": [("LICENSE-MIT", "MIT"), ("LICENSE-APACHE", "Apache-2.0"),
                  ("LLVM-exception", "LLVM-exception")],
    },
]

# Signatures used to tell which SPDX licenses a shipped file already covers.
SIGNATURES = [
    ("MIT", r"permission is hereby granted, free of charge"),
    ("Apache-2.0", r"apache license[\s,]+version 2\.0"),
    ("LLVM-exception", r"llvm exceptions to the apache 2\.0 license"),
    ("BSD-2-Clause", r"redistribution and use in source and binary forms"),
    ("BSD-3-Clause", r"neither the name"),
    ("ISC", r"permission to use, copy, modify,? and/or distribute this software"),
    ("0BSD", r"permission to use, copy, modify,? and/or distribute this software"),
    ("Zlib", r"provided ['‘]as-is['’], without any express or implied"),
    ("Unicode-3.0", r"unicode license|unicode, inc\. license agreement"),
    ("CC0-1.0", r"cc0|creative commons legal code"),
    ("BSL-1.0", r"boost software license"),
    ("OFL-1.1", r"sil open font license"),
    ("Ubuntu-font-1.0", r"ubuntu font licen[cs]e"),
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
    """Packages compiled into the shipped binaries for `triple`, keyed by id.

    Each package dict gets a "_features" key with the features enabled for it."""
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
    return {pid: dict(packages[pid], _features=nodes[pid].get("features", [])) for pid in seen}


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


def satisfied(tree, ids: Set[str]) -> bool:
    """True when using the licenses in `ids` satisfies the expression."""
    if tree[0] == "id":
        return id_str(tree) in ids
    results = [satisfied(child, ids) for child in tree[1]]
    return any(results) if tree[0] == "or" else all(results)


def id_str(node) -> str:
    _, name, exc = node
    return name if exc is None else f"{name} WITH {exc}"


def choose(tree) -> Optional[List[str]]:
    """Licenses from ALLOWED NetFix uses the component under, or None.

    OR: prefer an alternative that is exactly MIT, then exactly Apache-2.0, then
    the first alternative that can be satisfied. AND: every part is required."""
    if tree[0] == "id":
        return [id_str(tree)] if id_str(tree) in ALLOWED else None
    picks = [choose(child) for child in tree[1]]
    if tree[0] == "and":
        if any(p is None for p in picks):
            return None
        return [x for p in picks for x in p]
    options = [p for p in picks if p is not None]
    for pref in PREFERENCE:
        if [pref] in options:
            return [pref]
    return options[0] if options else None


def has_alternatives(tree) -> bool:
    return tree[0] == "or" or tree[0] == "and" and any(has_alternatives(c) for c in tree[1])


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
    path = SPDX_DIR / f"{spdx}.txt"
    if not path.is_file():
        raise PolicyError(f"missing standard license text {path.relative_to(ROOT).as_posix()}")
    return normalize(path.read_text(encoding="utf-8"))


def is_copyleft(ident: str) -> bool:
    return bool(COPYLEFT_ID.match(ident))


# ------------------------------------------------------------------ inventory
class Report:
    """What the policy decided, printed after a successful run."""

    def __init__(self) -> None:
        self.used: Dict[str, int] = {}  # license used under -> number of components
        self.exceptions: List[str] = []
        self.native: List[str] = []
        self.bundled: List[str] = []


def policy(label: str, name: str, expr: str, tree, problems: List[str],
           report: Report) -> Optional[List[str]]:
    """Licenses the component is used under, or None (problem recorded)."""
    ids = [id_str(("id", n, e)) for n, e in license_ids(tree)]
    needs_review = [i for i in ids if i.startswith("LicenseRef-") or is_copyleft(i)]
    chosen = choose(tree)
    exc = EXCEPTIONS.get(name)
    if exc is None:
        if needs_review:
            problems.append(f"{label}: {expr!r} contains {', '.join(needs_review)}; add an "
                            "EXCEPTIONS entry (expression, license used, justification)")
            return None
        if chosen is None:
            problems.append(f"{label}: {expr!r} has no alternative on the allow list "
                            f"({', '.join(sorted(ALLOWED))}); add an EXCEPTIONS entry if it "
                            "is acceptable")
            return None
        return chosen
    exc_expr, used, why = exc
    if exc_expr != expr:
        problems.append(f"{label}: EXCEPTIONS entry is for {exc_expr!r} but the crate now "
                        f"declares {expr!r}; review and update it")
        return None
    used_tree = parse_expr(used)
    used_ids = [id_str(("id", n, e)) for n, e in license_ids(used_tree)]
    if has_alternatives(used_tree) or not satisfied(tree, set(used_ids)) or \
            any(is_copyleft(i) for i in used_ids):
        problems.append(f"{label}: EXCEPTIONS 'used under' {used!r} is not a single "
                        f"non-copyleft choice allowed by {expr!r}")
        return None
    report.exceptions.append(f"{name}: {expr} -> used under {used}. {why}")
    return used_ids


def native_findings(pkg: dict, problems: List[str], report: Report) -> None:
    """Flags crates that compile, bundle or link native code; they must be reviewed."""
    name, crate_dir = pkg["name"], Path(pkg["manifest_path"]).parent
    build_deps = sorted({d["name"] for d in pkg.get("dependencies", [])
                         if d.get("kind") == "build"} & NATIVE_BUILD_DEPS)
    sources, libs = [], []
    for path in crate_dir.rglob("*"):
        rel = path.relative_to(crate_dir)
        if any(part in ("target", ".git", "tests", "benches", "examples") for part in rel.parts):
            continue
        ext = path.suffix.lower()
        if ext in NATIVE_SOURCE_EXT and path.is_file():
            sources.append(rel.as_posix())
        elif ext in NATIVE_LIB_EXT and path.is_file() and not LICENSE_NAME.search(path.stem):
            libs.append(rel.as_posix())
    if not (pkg.get("links") or build_deps or libs):
        return
    why = "; ".join(filter(None, [
        f"links={pkg['links']}" if pkg.get("links") else "",
        f"build-deps {', '.join(build_deps)}" if build_deps else "",
        f"prebuilt {', '.join(sorted(libs))}" if libs else "",
        f"{len(sources)} native source files" if sources else "",
    ]))
    label = f"{name} {pkg['version']}"
    review = NATIVE_REVIEW.get(name)
    if review is None:
        problems.append(f"{label}: builds or links native code ({why}); review it (licenses of "
                        "bundled third-party sources must be captured) and add it to "
                        "NATIVE_REVIEW")
        return
    feature, finding = review
    if feature is not None and feature in pkg.get("_features", []):
        state = f"feature {feature} ON: bundled sources are compiled"
    else:
        state = "no bundled native code compiled"
    report.native.append(f"{label} ({why}; {state}): {finding}")


def collect(fetch: bool = True) -> Tuple[dict, Report]:
    """Returns (notices document, policy report)."""
    if fetch:
        run_cargo("fetch", "--locked")
    by_id: Dict[str, dict] = {}
    platforms: Dict[str, Set[str]] = {}
    for platform, triples in PLATFORMS.items():
        for triple in triples:
            for pid, pkg in linked_packages(triple).items():
                if pid in by_id:
                    pkg["_features"] = sorted(set(pkg["_features"]) |
                                              set(by_id[pid]["_features"]))
                by_id[pid] = pkg
                platforms.setdefault(pid, set()).add(platform)

    problems: List[str] = []
    report = Report()
    texts: List[str] = []
    text_index: Dict[str, int] = {}
    components = []
    seen_crates: Set[str] = set()

    def text_id(text: str) -> int:
        # Texts that differ only in whitespace/line wrapping are the same text.
        key = " ".join(text.split())
        if key not in text_index:
            text_index[key] = len(texts)
            texts.append(text)
        return text_index[key]

    def used_note(tree, used: List[str]) -> str:
        return f"Used under {' AND '.join(used)}." if has_alternatives(tree) else ""

    def add(comp: dict, entries: List[Tuple[str, str]], used: List[str]) -> None:
        refs, seen_titles = [], set()
        for title, text in entries:
            key = (title, text_id(text))
            if key not in seen_titles:
                seen_titles.add(key)
                refs.append({"title": title, "id": key[1]})
        comp["texts"] = refs
        components.append(comp)
        for lic in used:
            report.used[lic] = report.used.get(lic, 0) + 1

    for pkg in sorted(by_id.values(), key=lambda p: (p["name"].lower(), p["version"])):
        name, version = pkg["name"], pkg["version"]
        seen_crates.add(name)
        label = f"{name} {version}"
        crate_dir = Path(pkg["manifest_path"]).parent
        native_findings(pkg, problems, report)
        expr = (pkg.get("license") or "").strip()
        if not expr:
            lf = pkg.get("license_file")
            problems.append(f"{label}: no SPDX license expression in its metadata" +
                            (f" (only license-file = {lf!r})" if lf else ""))
            continue
        try:
            tree = parse_expr(expr)
            used = policy(label, name, expr, tree, problems, report)
        except PolicyError as exc:
            problems.append(f"{label}: {exc}")
            continue
        if used is None:
            continue

        entries: List[Tuple[str, str]] = []
        bundled = BUNDLED.get(name)
        files = candidate_files(crate_dir)
        if bundled:
            report.bundled.append(f"{label}: {bundled[0]}")
            for rel in bundled[1]:
                for path in sorted((crate_dir / rel).glob("*")):
                    files.append((f"{rel}/{path.name}", path))
        copyleft_alt = name in EXCEPTIONS and any(
            is_copyleft(i) for i, _ in license_ids(tree))
        for title, path in files:
            raw = read_text(path)
            if raw is None or not raw.strip():
                continue
            if COPYLEFT_TEXT.search(raw[:2000]):
                if copyleft_alt:
                    continue  # text of the copyleft alternative NetFix does not use
                if not bundled:
                    problems.append(f"{label}: ships a GPL-family license text ({title}) "
                                    f"although its expression is {expr!r}; review what it "
                                    "covers and add a BUNDLED entry")
                    continue
            entries.append((title, normalize(raw)))
        have = covered_ids([t for _, t in entries])
        # Standard texts of the licenses NetFix uses the crate under, when the crate
        # does not ship them itself.
        for lic in used:
            for ident in lic.split(" WITH "):
                if ident in have:
                    continue
                try:
                    entries.append((ident, spdx_text(ident)))
                except PolicyError as err:
                    problems.append(f"{label}: {err}")
                have.add(ident)
        if not entries:
            problems.append(f"{label}: no license text found")
            continue
        add({
            "name": name,
            "version": version,
            "license": expr,
            "url": pkg.get("repository") or pkg.get("homepage") or
            f"https://crates.io/crates/{name}",
            "platforms": [p for p in PLATFORM_ORDER if p in platforms[pkg["id"]]],
            "note": " ".join(filter(None, [NOTES.get(name, ""), BUNDLED.get(name, ("",))[0],
                                           used_note(tree, used)])),
        }, entries, used)

    for syn in SYNTHETIC:
        tree = parse_expr(syn["license"])
        used = policy(syn["name"], syn["name"], syn["license"], tree, problems, report)
        if used is None:
            continue
        try:
            entries = [(title, spdx_text(spdx)) for title, spdx in syn["texts"]]
        except PolicyError as err:
            problems.append(f"{syn['name']}: {err}")
            continue
        add({
            "name": syn["name"],
            "version": syn["version"],
            "license": syn["license"],
            "url": syn["url"],
            "platforms": list(PLATFORM_ORDER),
            "note": f"{syn['note']} {used_note(tree, used)}".strip(),
        }, entries, used)

    for stale in sorted(set(EXCEPTIONS) - seen_crates):
        problems.append(f"EXCEPTIONS entry {stale!r} matches no linked crate; remove it")
    for stale in sorted(set(BUNDLED) - seen_crates):
        problems.append(f"BUNDLED entry {stale!r} matches no linked crate; remove it")
    for stale in sorted(set(NATIVE_REVIEW) - seen_crates):
        problems.append(f"NATIVE_REVIEW entry {stale!r} matches no linked crate; remove it")

    if problems:
        raise PolicyError(f"license policy violations ({len(problems)}):\n  - " +
                          "\n  - ".join(problems))
    components.sort(key=lambda c: (c["name"].lower(), c["version"]))
    doc = {
        "schema": 1,
        "generated_by": "scripts/third_party.py",
        "texts": texts,
        "components": components,
    }
    return doc, report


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


def summary(doc: dict, report: Report) -> str:
    counts = ", ".join(
        f"{p} {sum(1 for c in doc['components'] if p in c['platforms'])}" for p in PLATFORM_ORDER)
    lines = [f"{len(doc['components'])} components ({counts}), {len(doc['texts'])} distinct texts"]
    used = ", ".join(f"{k} {v}" for k, v in sorted(report.used.items(), key=lambda x: (-x[1], x[0])))
    lines.append(f"used under: {used}")
    unused = sorted(ALLOWED - {i for k in report.used for i in k.split(" WITH ")})
    if unused:
        lines.append(f"allowed but not needed now: {', '.join(unused)}")
    lines.append(f"exceptions ({len(report.exceptions)}):")
    lines += [f"  - {e}" for e in report.exceptions]
    lines.append(f"bundled third-party material ({len(report.bundled)}):")
    lines += [f"  - {b}" for b in report.bundled]
    lines.append(f"native code ({len(report.native)} crates, see NATIVE_REVIEW):")
    lines += [f"  - {n}" for n in sorted(report.native)]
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
        doc, report = collect(fetch=not args.no_fetch)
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
        print(f"{rel} is up to date\n{summary(doc, report)}")
        return 0
    write(NOTICES, content)
    print(f"wrote {rel} ({len(content.encode('utf-8'))} bytes)\n{summary(doc, report)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
