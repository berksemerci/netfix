#!/usr/bin/env python3
"""Third-party license inventory for Asbrun.

Computes the Rust crates that are actually linked into the Asbrun binaries on
Windows, macOS and Linux (normal dependencies only: no build-, dev- or
proc-macro crates), adds the components from ``third_party/manual.json``
(Rust standard library, compiler-builtins, fonts: facts cargo cannot see),
collects their license texts and copyright notices and writes
``third_party/notices.json`` (schema 2, see below), which the app embeds.

    python scripts/third_party.py                 # regenerate third_party/notices.json
    python scripts/third_party.py --check         # CI: fail if stale or anything is unresolved
    python scripts/third_party.py --text linux THIRD_PARTY_NOTICES.txt
    python scripts/third_party.py --sbom linux asbrun-linux.spdx.json

Exit status: 0 = up to date and nothing to review; 1 = policy violation, stale
file or MANUAL REVIEW REQUIRED items (all listed at the end of the output).

License policy
--------------
* Every license id that appears ANYWHERE in a component's SPDX expression must
  be on ALLOWED, or the component needs an EXCEPTIONS entry for that exact
  crate + version + expression that names each such id either as an unused
  alternative (``unused``, e.g. the GPL side of ``Apache-2.0 OR GPL-2.0-only``)
  or as a reviewed license Asbrun relies on (``accepted``). Copyleft ids can
  never be relied on; LicenseRef-* always needs review.
* ``used_under`` is chosen deterministically: the alternative needing the
  fewest licenses, then MIT, then Apache-2.0, then the ALLOWED order. An
  EXCEPTIONS entry fixes it explicitly.
* Expressions must be valid SPDX (see scripts/licensing/spdx.py); the legacy
  crates.io "/" separator is read as OR for Cargo metadata only.
* Every component needs a real copyright notice (unfilled template lines such
  as "Copyright (c) <year> <copyright holders>" do not count), taken verbatim
  from its license/NOTICE files or, failing that, its source headers.
  Otherwise it is listed for manual review until a REVIEW entry records where
  the notice comes from.
* License texts are identified by full-text comparison with the SPDX reference
  texts; a text of a license the expression does not mention, or a license
  file that matches no reference, is listed for review.
* Crates with a build script, ``links``, a native build dependency, or native
  sources/binaries need a NATIVE_REVIEW entry keyed by crate + version +
  expression + enabled features + .crate checksum (Cargo.lock).
* REVIEW / EXCEPTIONS / NATIVE_REVIEW / BUNDLED entries (scripts/licensing/
  reviews.py) must match exactly; a changed version, expression, feature set
  or checksum, and an entry that matches nothing, fail and say what to
  re-review.

Schema 2 of third_party/notices.json
------------------------------------
    {"schema": 2, "generated_by": "scripts/third_party.py",
     "spdx_license_list": "3.29",
     "toolchain": {"rustc": "1.100.1", "source": "rust-toolchain.toml"},
     "texts": ["<text 0>", ...],
     "components": [{
        "name", "version",
        "license":    original SPDX expression, verbatim,
        "used_under": SPDX expression of the licenses Asbrun relies on,
        "url", "platforms": subset of ["windows", "macos", "linux"],
        "linkage":    one of LINKAGES,
        "copyright":  [verbatim copyright lines],
        "note",
        "review":     (optional) ids and reasons of the reviews that apply,
        "texts":      [{"title", "id"}]   (id indexes the top-level "texts")
     }]}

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
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Dict, List, Optional, Sequence, Set, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))

from licensing import discovery, reviews, sbom, spdx, texts  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
NOTICES = ROOT / "third_party" / "notices.json"
MANUAL = ROOT / "third_party" / "manual.json"
SPDX_DIR = ROOT / "licenses"
REFERENCE_DIR = Path(__file__).resolve().parent / "licensing" / "reference"
ROOT_PACKAGE = "asbrun"
REPOSITORY_URL = "https://github.com/berksemerci/netfix"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
SCHEMA = 2

PLATFORMS: Dict[str, Tuple[str, ...]] = {
    "windows": ("x86_64-pc-windows-msvc",),
    "macos": ("aarch64-apple-darwin", "x86_64-apple-darwin"),
    "linux": ("x86_64-unknown-linux-gnu",),
}
PLATFORM_ORDER = list(PLATFORMS)

# How a component ends up in the shipped binaries (closed set).
LINKAGES = {
    "static": "Rust crate compiled and linked statically into the executables",
    "embedded-asset": "data (font, icon, ...) embedded into the executables as bytes",
    "toolchain-static": "part of the Rust toolchain (std, compiler-builtins) that rustc "
                        "links statically into every binary",
    "adapted-source": "code or method of another project ported into Asbrun's own source",
}

# ---------------------------------------------------------------- license policy
# Licenses a component may be used under without further review, in order of
# preference after MIT and Apache-2.0 (the order decides between alternatives).
# No strong copyleft. MPL-2.0 is the one weak (file-level) copyleft license
# allowed, last in the order so any permissive alternative wins: it covers the
# Stylo CSS engine of the GUI, which is linked unmodified; MPL-2.0 then only
# requires that its source stays available (crates.io, linked per component)
# and that its license text is shipped. It does not extend to Asbrun's code.
ALLOWED: Tuple[str, ...] = (
    "MIT", "Apache-2.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Zlib", "0BSD",
    "BSL-1.0", "Unicode-3.0", "CC0-1.0", "OFL-1.1", "MPL-2.0",
)
# License exceptions that may follow WITH on an allowed license.
ALLOWED_EXCEPTIONS: Tuple[str, ...] = ("LLVM-exception",)

# Crates used from vendor/ through [patch.crates-io] (see vendor/README.md),
# keyed by name and version: the SHA-256 of the crates.io .crate the copy was
# made from. They are inventoried like that crate; vendor/README.md records
# what differs.
VENDORED: Dict[Tuple[str, str], str] = {
    ("blitz-shell", "0.2.3"): "61ecda230035f39b13383f08e0cfc7159c92d194650ac8d57871a207ea0e52b7",
}

NATIVE_BUILD_DEPS = {"cc", "cmake", "bindgen", "pkg-config", "vcpkg", "nasm-rs", "autotools",
                     "cxx-build", "system-deps", "metal-build", "shaderc"}


class PolicyError(Exception):
    pass


@dataclass
class Tables:
    exceptions: List[dict] = field(default_factory=lambda: list(reviews.EXCEPTIONS))
    review: List[dict] = field(default_factory=lambda: list(reviews.REVIEW))
    native: List[dict] = field(default_factory=lambda: list(reviews.NATIVE_REVIEW))
    bundled: List[dict] = field(default_factory=lambda: list(reviews.BUNDLED))
    open: List[dict] = field(default_factory=lambda: list(reviews.OPEN))
    notes: Dict[str, str] = field(default_factory=lambda: dict(reviews.NOTES))


# --------------------------------------------------------------- cargo helpers
def cargo() -> str:
    exe = os.environ.get("CARGO") or shutil.which("cargo")
    if exe:
        return exe
    home = Path.home() / ".cargo" / "bin" / ("cargo.exe" if os.name == "nt" else "cargo")
    if home.is_file():
        return str(home)
    raise SystemExit("error: cargo not found (set CARGO or add it to PATH)")


def rustc_version() -> str:
    exe = os.environ.get("RUSTC") or shutil.which("rustc")
    if not exe:
        home = Path.home() / ".cargo" / "bin" / ("rustc.exe" if os.name == "nt" else "rustc")
        exe = str(home) if home.is_file() else None
    if not exe:
        raise PolicyError("rustc not found (set RUSTC or add it to PATH)")
    res = subprocess.run([exe, "-V"], capture_output=True, text=True, cwd=ROOT)
    m = re.match(r"rustc (\S+)", res.stdout or "")
    if res.returncode != 0 or not m:
        raise PolicyError(f"`rustc -V` failed: {res.stderr.strip()}")
    return m.group(1)


def run_cargo(*args: str) -> str:
    cmd = [cargo(), *args, "--manifest-path", str(ROOT / "Cargo.toml")]
    res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8")
    if res.returncode != 0:
        sys.stderr.write(res.stderr)
        raise SystemExit(f"error: {' '.join(cmd)} failed")
    return res.stdout


def lock_checksums(lock: Path) -> Dict[Tuple[str, str], str]:
    """(name, version) -> sha256 of the .crate file, from Cargo.lock."""
    out: Dict[Tuple[str, str], str] = {}
    cur: Dict[str, str] = {}

    def flush():
        if "name" in cur and "version" in cur and "checksum" in cur:
            out[(cur["name"], cur["version"])] = cur["checksum"]

    for line in lock.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line == "[[package]]":
            flush()
            cur = {}
        m = re.match(r'^(name|version|checksum)\s*=\s*"([^"]*)"$', line)
        if m:
            cur[m.group(1)] = m.group(2)
    flush()
    return out


def linked_packages(triple: str) -> Dict[str, dict]:
    """Packages compiled into the shipped binaries for `triple`, keyed by id.

    Each package dict gets "_features" (features enabled for it)."""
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


def cargo_packages(fetch: bool) -> List[dict]:
    """Linked packages of all platforms with _platforms, _features and _checksum."""
    if fetch:
        run_cargo("fetch", "--locked")
    checksums = lock_checksums(ROOT / "Cargo.lock")
    by_id: Dict[str, dict] = {}
    for platform, triples in PLATFORMS.items():
        for triple in triples:
            for pid, pkg in linked_packages(triple).items():
                prev = by_id.get(pid)
                if prev:
                    pkg["_features"] = sorted(set(pkg["_features"]) | set(prev["_features"]))
                    pkg["_platforms"] = prev["_platforms"] | {platform}
                else:
                    pkg["_features"] = sorted(pkg["_features"])
                    pkg["_platforms"] = {platform}
                key = (pkg["name"], pkg["version"])
                vendored = Path(pkg["manifest_path"]).resolve().is_relative_to((ROOT / "vendor").resolve())
                pkg["_checksum"] = checksums.get(key) or (VENDORED.get(key, "") if vendored else "")
                by_id[pid] = pkg
    return sorted(by_id.values(), key=lambda p: (p["name"].lower(), p["version"]))


# ------------------------------------------------------------------ findings
@dataclass
class Finding:
    """Something a human must look at, resolvable by a REVIEW entry."""
    code: str      # stable id, matched by REVIEW "findings" patterns
    message: str


@dataclass
class Report:
    errors: List[str] = field(default_factory=list)          # policy violations
    unresolved: List[Tuple[str, Finding]] = field(default_factory=list)
    used: Counter = field(default_factory=Counter)
    exceptions: List[str] = field(default_factory=list)
    reviews: List[str] = field(default_factory=list)
    native: List[str] = field(default_factory=list)
    os_runtime: List[str] = field(default_factory=list)
    bundled: List[str] = field(default_factory=list)
    excluded: Counter = field(default_factory=Counter)
    deprecated: List[str] = field(default_factory=list)
    standard_texts: Counter = field(default_factory=Counter)


class Context:
    def __init__(self, tables: Tables, ids: spdx.SpdxList, identifier: texts.Identifier,
                 spdx_dir: Path = SPDX_DIR) -> None:
        self.tables = tables
        self.ids = ids
        self.identifier = identifier
        self.spdx_dir = spdx_dir
        self.report = Report()
        self.used_entries: Set[int] = set()   # id() of table entries that matched
        self.used_patterns: Set[Tuple[int, str]] = set()
        self.texts: List[str] = []
        self._text_index: Dict[str, int] = {}

    def text_id(self, text: str) -> int:
        # Texts that differ only in whitespace/line wrapping are the same text.
        key = " ".join(text.split())
        if key not in self._text_index:
            self._text_index[key] = len(self.texts)
            self.texts.append(text)
        return self._text_index[key]

    def standard_text(self, ident: str) -> str:
        path = self.spdx_dir / f"{ident}.txt"
        if not path.is_file():
            raise PolicyError(f"missing standard license text licenses/{ident}.txt")
        return texts.normalize_newlines(path.read_text(encoding="utf-8"))


def entry_label(e: dict) -> str:
    return f"{e.get('id', '?')} ({e.get('crate')} {e.get('version')})"


def find_entry(table: List[dict], name: str, version: str, expr: str, label: str,
               table_name: str, ctx: Context, extra: Optional[Dict[str, object]] = None
               ) -> Optional[dict]:
    """The entry for exactly this component; mismatching entries for it are errors."""
    match = None
    for e in table:
        if e.get("crate") != name or e.get("version") != version:
            continue
        diffs = []
        if e.get("license") != expr:
            diffs.append(f"license expression {e.get('license')!r} -> {expr!r}")
        for key, value in (extra or {}).items():
            if e.get(key) != value:
                diffs.append(f"{key} {e.get(key)!r} -> {value!r}")
        ctx.used_entries.add(id(e))
        if diffs:
            ctx.report.errors.append(
                f"{label}: {table_name} entry {e.get('id')} no longer matches ("
                + "; ".join(diffs) + f"); re-review the crate and update the entry")
            continue
        match = e
    return match


def stale_entries(ctx: Context, components: Dict[str, List[str]]) -> None:
    for table_name, table in (("EXCEPTIONS", ctx.tables.exceptions),
                              ("REVIEW", ctx.tables.review),
                              ("NATIVE_REVIEW", ctx.tables.native),
                              ("BUNDLED", ctx.tables.bundled),
                              ("OPEN", ctx.tables.open)):
        for e in table:
            if id(e) in ctx.used_entries:
                continue
            versions = components.get(e.get("crate"), [])
            if e.get("version") in versions:
                ctx.report.errors.append(
                    f"{table_name} entry {e.get('id')} ({e.get('crate')} {e.get('version')}) is "
                    "no longer needed (nothing in the crate triggers it any more); remove it")
            elif versions:
                ctx.report.errors.append(
                    f"{table_name} entry {e.get('id')} is for {e.get('crate')} "
                    f"{e.get('version')}, but the inventory now has version(s) "
                    f"{', '.join(versions)}; re-review that version and update the entry")
            else:
                ctx.report.errors.append(
                    f"{table_name} entry {e.get('id')} ({e.get('crate')}) matches no "
                    "component any more; remove it")
    for e in ctx.tables.review:
        if id(e) not in ctx.used_entries:
            continue
        for pat in e.get("findings", []):
            if (id(e), pat) not in ctx.used_patterns:
                ctx.report.errors.append(
                    f"REVIEW entry {e.get('id')}: finding {pat!r} no longer occurs for "
                    f"{e.get('crate')} {e.get('version')}; remove it from the entry")


# -------------------------------------------------------------------- policy
def rank(leaf: tuple) -> Optional[Tuple[int, int]]:
    """Preference rank of an acceptable leaf (lower is better), None if not allowed."""
    _, ident, plus, exc = leaf
    if plus or ident not in ALLOWED:
        return None
    if exc is not None and exc not in ALLOWED_EXCEPTIONS:
        return None
    return (ALLOWED.index(ident), 0 if exc is None else 1)


def apply_policy(name: str, version: str, expr_text: str, legacy: bool, label: str,
                 ctx: Context) -> Optional[Tuple[spdx.Expression, str, Optional[dict]]]:
    """(parsed expression, used_under expression, EXCEPTIONS entry or None), or None."""
    rep = ctx.report
    try:
        expr = spdx.parse(expr_text, legacy_slash=legacy, ids=ctx.ids)
    except spdx.SpdxError as err:
        rep.errors.append(f"{label}: invalid SPDX expression: {err}")
        return None
    for dep in expr.deprecated:
        rep.deprecated.append(f"{label}: {expr_text!r} uses the deprecated SPDX id {dep}")
    exc = find_entry(ctx.tables.exceptions, name, version, expr_text, label, "EXCEPTIONS", ctx)
    leaves = expr.leaves()
    # Ids not on the allow list, wherever they appear in the expression.
    flagged: List[str] = []
    for _, ident, plus, wexc in leaves:
        lic = ident + ("+" if plus else "")
        if plus or ident not in ALLOWED:
            flagged.append(lic)
        if wexc and wexc not in ALLOWED_EXCEPTIONS:
            flagged.append(wexc)
    flagged = sorted(set(flagged))

    if exc is None:
        if flagged:
            kinds = ", ".join(f"{i} ({classify(i)})" for i in flagged)
            rep.errors.append(
                f"{label}: {expr_text!r} contains {kinds}, which is not on the allow list; "
                "even as an unused alternative it needs an EXCEPTIONS entry for this exact "
                "crate, version and expression")
            return None
        chosen = spdx.choose(expr.tree, rank)
        if chosen is None:  # cannot happen when nothing is flagged
            rep.errors.append(f"{label}: no allowed choice in {expr_text!r}")
            return None
        return expr, " AND ".join(chosen), None

    # Reviewed exception.
    ok = True
    unused = list(exc.get("unused", []))
    accepted = list(exc.get("accepted", []))
    try:
        used_expr = spdx.parse(exc.get("used_under", ""), ids=ctx.ids)
    except spdx.SpdxError as err:
        rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')}: invalid used_under: {err}")
        return None
    if not spdx.is_conjunction(used_expr.tree):
        rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')}: used_under "
                          f"{used_expr.text!r} must be a single license or an AND of licenses")
        ok = False
    used_leaves = [spdx.leaf_str(x) for x in used_expr.leaves()]
    if not spdx.satisfied(expr.tree, used_leaves):
        rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')}: used_under "
                          f"{used_expr.text!r} does not satisfy {expr_text!r}")
        ok = False
    used_ids = set(spdx.license_ids(used_expr.tree))
    for ident in sorted(used_ids):
        if forbidden(ident):
            rep.errors.append(f"{label}: {ident} is copyleft and would apply to Asbrun "
                              f"(used_under {used_expr.text!r}); not allowed")
            ok = False
    for ident in flagged:
        base = ident.rstrip("+")
        if ident in unused or base in unused:
            if base in used_ids:
                rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')} lists {ident} as unused "
                                  f"but used_under {used_expr.text!r} relies on it")
                ok = False
        elif ident in accepted:
            if spdx.is_copyleft(base):
                rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')} accepts copyleft "
                                  f"{ident}; copyleft can only be an unused alternative")
                ok = False
        else:
            rep.errors.append(f"{label}: {ident} ({classify(ident)}) in {expr_text!r} is "
                              f"neither 'unused' nor 'accepted' in EXCEPTIONS {exc.get('id')}")
            ok = False
    for ident in sorted(used_ids):
        if ident not in ALLOWED and ident not in ALLOWED_EXCEPTIONS and ident not in accepted:
            rep.errors.append(f"{label}: used_under relies on {ident}, which is neither allowed "
                              f"nor 'accepted' in EXCEPTIONS {exc.get('id')}")
            ok = False
    for ident in unused + accepted:
        if ident not in flagged:
            rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')} lists {ident}, which is not "
                              f"a non-allowed id of {expr_text!r}; fix the entry")
            ok = False
    if not ok:
        return None
    rep.exceptions.append(f"{exc.get('id')} {label}: {expr_text} -> used under "
                          f"{used_expr.text}. {exc.get('reason', '')}")
    return expr, used_expr.text, exc


def forbidden(ident: str) -> bool:
    """Copyleft that may not be relied on (MPL-2.0 is allowed, see ALLOWED)."""
    return spdx.is_copyleft(ident) and ident not in ALLOWED


def classify(ident: str) -> str:
    base = ident.rstrip("+")
    if base.startswith(("LicenseRef-", "DocumentRef-")):
        return "custom license reference"
    if spdx.is_copyleft(base):
        return "copyleft"
    if base in ALLOWED_EXCEPTIONS or ident in ALLOWED:
        return "allowed"
    return "not allow-listed"


# -------------------------------------------------------------- header review
_HOLDER_NOISE = re.compile(
    r"copyright|\(c\)|©|all rights reserved|spdx-filecopyrighttext:|\bby\b|"
    r"\d{4}(?:\s*[-–,]+\s*(?:\d{4}|present))*|[<(\[][^>)\]]*@[^>)\]]*[>)\]]", re.I)
_TEAM = re.compile(r"(?:^the\s+|\band\s+|^)([\w.\-]+(?:\s+[\w.\-]+){0,2}?)\s+"
                   r"(?:project\s+)?(?:authors|developers|contributors|team|project)\b", re.I)


def holder(line: str) -> str:
    line = re.split(r"\.\s+See\b|\s+Licensed\b|\s+and licensed\b", line)[0]
    h = _HOLDER_NOISE.sub(" ", line)
    h = re.sub(r"[^\w\s.&'-]", " ", h)
    h = re.sub(r"\s+", " ", h).strip(" .,-").lower()
    return h


def name_words(s: str) -> Set[str]:
    return {w for w in re.findall(r"[a-z0-9]+", s.lower()) if len(w) > 2}


def own_holder(h: str, own: List[str], authors: List[str], context_words: Set[str]) -> bool:
    if not h:
        return True
    for o in own:
        if o and (o in h or h in o):
            return True
    hw = name_words(h)
    for a in authors:
        aw = name_words(re.sub(r"<[^>]*>", " ", a))
        if aw and (aw <= hw or (len(aw & hw) >= 2)):
            return True
    # "The <project> Authors", "... and <project> contributors" where <project>
    # is the crate's own name or repository.
    for m in _TEAM.finditer(h):
        words = name_words(m.group(1)) - {"the", "and"}
        if words and words <= context_words:
            return True
    return False


_FAMILY = [
    (re.compile(r"apache", re.I), "Apache"),
    (re.compile(r"\bMIT\b", re.I), "MIT"),
    (re.compile(r"\bBSD\b", re.I), "BSD"),
    (re.compile(r"\b(?:L|A)?GPL|GNU\b", re.I), "GPL"),
    (re.compile(r"mozilla|\bMPL\b", re.I), "MPL"),
    (re.compile(r"\bzlib\b", re.I), "Zlib"),
    (re.compile(r"\bboost\b|\bBSL\b", re.I), "BSL"),
    (re.compile(r"\bISC\b", re.I), "ISC"),
    (re.compile(r"unlicense", re.I), "Unlicense"),
    (re.compile(r"public domain|\bCC0\b", re.I), "PublicDomain"),
    (re.compile(r"unicode", re.I), "Unicode"),
]


def families_of_ids(ids: Sequence[str]) -> Set[str]:
    out = set()
    for i in ids:
        for rx, fam in _FAMILY:
            if rx.search(i):
                out.add(fam)
        if i.startswith(("0BSD",)):
            out.add("BSD")
        if i.startswith("CC0"):
            out.add("PublicDomain")
    return out


def header_findings(scan: discovery.Scan, expr: spdx.Expression, own: List[str],
                    authors: List[str], context_words: Set[str],
                    ctx: Context) -> Tuple[List[Finding], List[str]]:
    """(findings for third-party headers, the crate's own header copyright lines)."""
    ids = spdx.license_ids(expr.tree)
    fams = families_of_ids(ids)
    groups: Dict[str, List[str]] = {}
    own_lines: List[str] = []
    for h in scan.headers:
        where = f"{h.rel}:{h.line}"
        if h.kind == "copyright":
            hd = holder(h.text)
            if own_holder(hd, own, authors, context_words):
                if h.text not in own_lines:
                    own_lines.append(h.text)
                continue
            groups.setdefault(f"header-copyright:{hd}", []).append(f"{where} {h.text!r}")
        elif h.kind == "spdx":
            try:
                hx = spdx.parse(h.text.strip(), ids=ctx.ids)
                hids = set(spdx.license_ids(hx.tree))
                if hids <= set(ids):
                    continue
                key = hx.canonical
            except spdx.SpdxError:
                key = h.text.strip()
            groups.setdefault(f"header-spdx:{key}", []).append(where)
        else:
            mentioned = {fam for rx, fam in _FAMILY if rx.search(h.text)}
            extra = mentioned - fams
            if not mentioned or not extra:
                continue
            groups.setdefault(f"header-license:{'+'.join(sorted(extra))}", []).append(
                f"{where} {h.text[:100]!r}")
    out = []
    for code in sorted(groups):
        locs = groups[code]
        more = f" (+{len(locs) - 3} more)" if len(locs) > 3 else ""
        out.append(Finding(code, f"source header differs from the crate's own authors/license: "
                                 f"{'; '.join(locs[:3])}{more}"))
    return out, own_lines


# ----------------------------------------------------------------- components
@dataclass
class TextEntry:
    title: str
    text: str
    crate_file: bool   # shipped by the component (False: standard SPDX text added)


def resolve_reviews(name: str, version: str, expr_text: str, label: str,
                    findings: List[Finding], ctx: Context) -> List[dict]:
    """Applies REVIEW entries; unresolved findings go to the manual review list."""
    applied = []
    exact = find_entry(ctx.tables.review, name, version, expr_text, label, "REVIEW", ctx)
    for f in findings:
        resolved = False
        if exact is not None:
            for pat in exact.get("findings", []):
                if pat == f.code or (pat.endswith("*") and f.code.startswith(pat[:-1])):
                    ctx.used_patterns.add((id(exact), pat))
                    resolved = True
        if not resolved:
            ctx.report.unresolved.append((label, f))
    if exact is not None and any((id(exact), p) in ctx.used_patterns
                                 for p in exact.get("findings", [])):
        applied.append(exact)
        ctx.report.reviews.append(f"{exact.get('id')} {label}: {exact.get('reason', '')}")
    return applied


def open_findings(name: str, version: str, expr_text: str, label: str,
                  ctx: Context) -> List[Finding]:
    """OPEN entries: questions the audit could not settle; always on the review list."""
    e = find_entry(ctx.tables.open, name, version, expr_text, label, "OPEN", ctx)
    return [Finding(f"open:{e.get('id')}", e.get("question", ""))] if e else []


def native_check(pkg: dict, scan: discovery.Scan, label: str, expr_text: str,
                 ctx: Context) -> None:
    build_deps = sorted({d["name"] for d in pkg.get("dependencies", [])
                         if d.get("kind") == "build"} & NATIVE_BUILD_DEPS)
    custom_build = scan.build_rs or any(
        "custom-build" in t.get("kind", []) for t in pkg.get("targets", []))
    reasons = []
    if pkg.get("links"):
        reasons.append(f"links={pkg['links']}")
    if build_deps:
        reasons.append(f"build-deps {', '.join(build_deps)}")
    if custom_build:
        reasons.append("build script")
    if scan.native_sources:
        reasons.append(f"native sources {', '.join(scan.native_sources[:5])}"
                       + (" …" if len(scan.native_sources) > 5 else ""))
        if scan.native_headers:
            reasons.append(f"{len(scan.native_headers)} C/C++ headers")
    if scan.native_binaries:
        reasons.append(f"prebuilt {', '.join(scan.native_binaries)}")
    if not reasons:
        return
    why = "; ".join(reasons)
    key = {"features": list(pkg.get("_features", [])), "checksum": pkg.get("_checksum", "")}
    entry = find_entry(ctx.tables.native, pkg["name"], pkg["version"], expr_text, label,
                       "NATIVE_REVIEW", ctx, extra=key)
    if entry is None:
        if not any(e.get("crate") == pkg["name"] and e.get("version") == pkg["version"]
                   for e in ctx.tables.native):
            ctx.report.errors.append(
                f"{label}: native code / build script ({why}); review whether it reaches the "
                "binary for the enabled features and add a NATIVE_REVIEW entry with "
                f"\"license\": {expr_text!r}, \"features\": {json.dumps(key['features'])}, "
                f"\"checksum\": {key['checksum']!r}")
        return
    reach = entry.get("reaches_binary", [])
    state = (f"native material reaches the binary on {', '.join(reach)}" if reach
             else "no native material reaches the binary")
    ctx.report.native.append(f"{entry.get('id')} {label} ({why}): {state}. "
                             f"{entry.get('reason', '')}")
    for lib in entry.get("os_runtime", []):
        ctx.report.os_runtime.append(f"{lib} (via {label})")


def crate_component(pkg: dict, ctx: Context) -> Optional[dict]:
    name, version = pkg["name"], pkg["version"]
    label = f"{name} {version}"
    rep = ctx.report
    crate_dir = Path(pkg["manifest_path"]).parent
    if pkg.get("source") not in (None, CRATES_IO) and not pkg.get("_fixture"):
        rep.errors.append(f"{label}: source {pkg.get('source')!r} is not crates.io; the "
                          "inventory and SBOM assume crates.io packages")
    if not pkg.get("_checksum") and not pkg.get("_fixture"):
        rep.errors.append(f"{label}: no checksum in Cargo.lock")
    expr_text = (pkg.get("license") or "").strip()
    if not expr_text:
        lf = pkg.get("license_file")
        rep.errors.append(f"{label}: no SPDX license expression in its metadata"
                          + (f" (only license-file = {lf!r})" if lf else ""))
        return None
    pol = apply_policy(name, version, expr_text, True, label, ctx)
    scan = discovery.scan_crate(crate_dir, pkg.get("license_file"))
    native_check(pkg, scan, label, expr_text, ctx)
    for d in scan.excluded:
        rep.excluded[d.rstrip("/")] += 1
    if pol is None:
        return None
    expr, used_under, exc = pol
    expr_ids = set(spdx.license_ids(expr.tree))
    unused = set(exc.get("unused", [])) if exc else set()
    findings: List[Finding] = [Finding(f"file-{code}:{rel}", msg)
                               for code, rel, msg in scan.problems]

    bundled = find_entry(ctx.tables.bundled, name, version, expr_text, label, "BUNDLED", ctx,
                         extra={"features": list(pkg.get("_features", [])),
                                "checksum": pkg.get("_checksum", "")})
    if bundled:
        rep.bundled.append(f"{bundled.get('id')} {label}: {bundled.get('reason', '')}")

    entries: List[TextEntry] = []
    covered: Set[str] = set()
    real: List[str] = []
    templ: List[str] = []
    for lf in scan.files:
        if not lf.text:
            continue
        ident = ctx.identifier.identify(lf.text) if lf.category == "license" else None
        if ident is not None:
            copyleft = [i for i in ident.ids if spdx.is_copyleft(i)]
            if copyleft and set(copyleft) <= unused and not bundled:
                continue  # text of the declined copyleft alternative: not shipped
            for i in ident.ids:
                if i in expr_ids:
                    covered.add(i)
                elif forbidden(i) and not bundled:
                    rep.errors.append(
                        f"{label}: ships a {i} text ({lf.rel}) although its expression is "
                        f"{expr_text!r}; review what it covers and add a BUNDLED entry")
                elif not bundled:
                    findings.append(Finding(
                        f"text-mismatch:{lf.rel}:{i}",
                        f"{lf.rel} is a {i} text, but the declared expression is {expr_text!r}"))
            if not ident.ids and texts.looks_like_license_terms(lf.text) \
                    and (ident.total >= 60 or lf.rel.upper().startswith(("LICENSE", "LICENCE"))):
                findings.append(Finding(
                    f"text-unidentified:{lf.rel}",
                    f"{lf.rel} matches no SPDX reference text; check which license it is"))
            elif ident.ids and ident.unexplained:
                findings.append(Finding(
                    f"text-extra:{lf.rel}",
                    f"{lf.rel} contains {', '.join(ident.ids)} plus {ident.leftover} words of "
                    "other text; check what else it licenses"))
        r, t = texts.copyright_lines(lf.text)
        real += [x for x in r if x not in real]
        templ += [x for x in t if x not in templ]
        title = lf.rel
        if lf.category == "notice" and "/" in lf.rel:
            title = f"NOTICE ({lf.rel})"
        entries.append(TextEntry(title, texts.normalize_newlines(lf.text), True))

    bundled_copyright: List[str] = []
    if bundled:
        add_bundled(bundled, crate_dir, label, entries, ctx)
        bundled_copyright = list(bundled.get("copyright", []))
        # Licenses of the bundled material: Asbrun relies on them too. Their
        # texts come with the entry ("texts"/"excerpts").
        extra_ids: List[str] = []
        for ident in bundled.get("additional", []):
            if ident not in ctx.ids.licenses:
                rep.errors.append(f"{label}: BUNDLED {bundled.get('id')}: unknown SPDX id "
                                  f"{ident!r}")
            elif forbidden(ident):
                rep.errors.append(f"{label}: BUNDLED {bundled.get('id')}: {ident} is copyleft "
                                  "and would apply to Asbrun; not allowed")
            elif ident not in used_under.split(" AND "):
                extra_ids.append(ident)
            covered.add(ident)
        if extra_ids:
            used_under = " AND ".join([f"({used_under})" if " OR " in used_under else used_under]
                                      + extra_ids)

    # Standard texts of the licenses Asbrun relies on that the crate does not ship.
    used_leaves = spdx.parse(used_under, ids=ctx.ids).leaves()
    for leaf in used_leaves:
        for ident in (leaf[1], leaf[3]):
            if ident is None or ident in covered:
                continue
            try:
                entries.append(TextEntry(ident, ctx.standard_text(ident), False))
                rep.standard_texts[ident] += 1
            except PolicyError as err:
                rep.errors.append(f"{label}: {err}")
            covered.add(ident)

    # Copyright notices.
    authors = list(pkg.get("authors") or [])
    own = [holder(x) for x in real]
    context_words = name_words(name) | name_words(pkg.get("repository") or "") | \
        name_words(pkg.get("homepage") or "")
    hfind, header_lines = header_findings(scan, expr, own, authors, context_words, ctx)
    findings += hfind
    copyright = list(real)
    if not copyright and header_lines:
        copyright = header_lines
    copyright += [x for x in bundled_copyright if x not in copyright]
    if not copyright:
        where = []
        if templ:
            where.append(f"only unfilled template line(s): {'; '.join(templ[:2])}")
        where.append(f"Cargo authors: {', '.join(authors) if authors else '(none)'}")
        findings.append(Finding(
            "missing-copyright",
            "no copyright notice in its license files or source headers (" +
            "; ".join(where) + "); record where the notice comes from in a REVIEW entry"))

    findings += open_findings(name, version, expr_text, label, ctx)
    applied = resolve_reviews(name, version, expr_text, label, findings, ctx)
    for e in applied:
        for line in e.get("copyright", []):
            if texts.has_template(line):
                rep.errors.append(f"{label}: REVIEW {e.get('id')} copyright line {line!r} is "
                                  "an unfilled template")
            elif line not in copyright:
                copyright.append(line)
    for lic in used_under.split(" AND "):
        rep.used[lic] += 1
    note = " ".join(filter(None, [ctx.tables.notes.get(name, ""),
                                  bundled.get("note", "") if bundled else ""]))
    review = "; ".join(f"{e.get('id')}: {e.get('reason', '')}" for e in
                       ([exc] if exc else []) + applied)
    return finish_component(ctx, {
        "name": name,
        "version": version,
        "license": expr_text,
        "used_under": used_under,
        "url": pkg.get("repository") or pkg.get("homepage") or
        f"https://crates.io/crates/{name}",
        "platforms": [p for p in PLATFORM_ORDER if p in pkg.get("_platforms", ())],
        "linkage": "static",
        "copyright": copyright,
        "note": note,
        "review": review,
    }, entries)


_EXCERPT_PREFIX = re.compile(r"^\s*(?://[/!]?|/\*+|\*+/?|#)\s?")


def add_bundled(entry: dict, crate_dir: Path, label: str, entries: List[TextEntry],
                ctx: Context) -> None:
    """Adds the texts a BUNDLED entry names: files under licenses/ ("texts") and
    verbatim line ranges of the crate's own sources ("excerpts", comment markers
    removed), e.g. a license notice that only exists as a source comment."""
    root = ctx.spdx_dir.parent
    for t in entry.get("texts", []):
        p = (root / t.get("path", "")).resolve()
        if not p.is_file() or not p.is_relative_to(ctx.spdx_dir.resolve()):
            ctx.report.errors.append(f"{label}: BUNDLED {entry.get('id')}: text "
                                     f"{t.get('path')!r} does not exist under licenses/")
            continue
        entries.append(TextEntry(t["title"], texts.normalize_newlines(
            p.read_text(encoding="utf-8")), True))
    for ex in entry.get("excerpts", []):
        p = crate_dir / ex.get("file", "")
        try:
            lines = p.read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError) as err:
            ctx.report.errors.append(f"{label}: BUNDLED {entry.get('id')}: {err}")
            continue
        start, end = int(ex["start"]), int(ex["end"])
        if not 1 <= start <= end <= len(lines):
            ctx.report.errors.append(f"{label}: BUNDLED {entry.get('id')}: lines {start}-{end} "
                                     f"outside {ex.get('file')}")
            continue
        body = "\n".join(_EXCERPT_PREFIX.sub("", x, count=1) for x in lines[start - 1:end])
        entries.append(TextEntry(ex["title"], texts.normalize_newlines(body), True))


def finish_component(ctx: Context, comp: dict, entries: List[TextEntry]) -> dict:
    refs, seen = [], set()
    for e in entries:
        key = (e.title, ctx.text_id(e.text))
        if key not in seen:
            seen.add(key)
            refs.append({"title": key[0], "id": key[1]})
    comp["texts"] = refs
    if not comp.get("review"):
        comp.pop("review", None)
    return comp


# ------------------------------------------------------------- manual.json
MANUAL_KEYS = {"name", "version", "license", "used_under", "url", "platforms", "linkage",
               "copyright", "note", "texts"}


def load_manual(path: Path) -> dict:
    if not path.is_file():
        raise PolicyError(f"{path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else path} "
                          "is missing")
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as err:
        raise PolicyError(f"{path.name}: invalid JSON: {err}")


def ensure_manual_placeholder(path: Path, rustc: str) -> bool:
    """Creates a minimal placeholder manual.json if (and only if) none exists."""
    doc = {
        "_placeholder": "Written by scripts/third_party.py because the file did not exist. "
                        "Replace it with the audited Rust toolchain and font components.",
        "toolchain": {"rustc": rustc, "source": "rust-toolchain.toml"},
        "components": [],
    }
    try:
        with open(path, "x", encoding="utf-8", newline="\n") as fh:
            fh.write(json.dumps(doc, indent=1, ensure_ascii=False) + "\n")
        return True
    except FileExistsError:
        return False


def manual_components(manual: dict, rustc: Optional[str], ctx: Context,
                      root: Path = ROOT) -> Tuple[dict, List[dict]]:
    rep = ctx.report
    tc = manual.get("toolchain") or {}
    if not isinstance(tc.get("rustc"), str) or not tc.get("rustc"):
        rep.errors.append("manual.json: toolchain.rustc is missing")
    elif rustc is not None and tc["rustc"] != rustc:
        rep.errors.append(f"Rust toolchain changed ({tc['rustc']} → {rustc}): re-audit std "
                          "licenses and update third_party/manual.json")
    toolchain = {"rustc": tc.get("rustc", ""), "source": tc.get("source", "rust-toolchain.toml")}
    if manual.get("_placeholder"):
        rep.unresolved.append(("third_party/manual.json", Finding(
            "manual-placeholder", "manual.json is a placeholder: the Rust standard library, "
            "compiler-builtins and font components are not audited yet")))
    out = []
    for i, c in enumerate(manual.get("components", [])):
        label = f"manual.json component {c.get('name', i)!r} {c.get('version', '')}".strip()
        missing = sorted(k for k in MANUAL_KEYS if k not in c)
        if missing:
            rep.errors.append(f"{label}: missing field(s) {', '.join(missing)}")
            continue
        unknown = sorted(set(c) - MANUAL_KEYS - {"review"})
        if unknown:
            rep.errors.append(f"{label}: unknown field(s) {', '.join(unknown)}")
        if c["linkage"] not in LINKAGES:
            rep.errors.append(f"{label}: linkage {c['linkage']!r} is not one of "
                              f"{', '.join(LINKAGES)}")
            continue
        plats = c["platforms"]
        if not isinstance(plats, list) or not plats or any(p not in PLATFORMS for p in plats):
            rep.errors.append(f"{label}: platforms must be a non-empty subset of "
                              f"{PLATFORM_ORDER}")
            continue
        pol = apply_policy(c["name"], c["version"], c["license"], False, label, ctx)
        if pol is None:
            continue
        expr, chosen, exc = pol
        try:
            declared = spdx.parse(c["used_under"], ids=ctx.ids)
        except spdx.SpdxError as err:
            rep.errors.append(f"{label}: invalid used_under: {err}")
            continue
        dleaves = [spdx.leaf_str(x) for x in declared.leaves()]
        if not spdx.is_conjunction(declared.tree) or not spdx.satisfied(expr.tree, dleaves):
            rep.errors.append(f"{label}: used_under {c['used_under']!r} is not a choice that "
                              f"satisfies {c['license']!r}")
            continue
        eleaves = {spdx.leaf_str(x) for x in expr.leaves()}
        # EXCEPTIONS "additional": licenses of third-party material inside the
        # component that its declared license does not mention (reviewed).
        additional = set(exc.get("additional", [])) if exc else set()
        stray = [x for x in dleaves if x not in eleaves and x not in additional]
        for x in sorted(additional):
            if x not in dleaves:
                rep.errors.append(f"{label}: EXCEPTIONS {exc.get('id')} lists additional {x}, "
                                  f"which used_under {c['used_under']!r} does not contain")
            elif spdx.is_copyleft(x):
                rep.errors.append(f"{label}: additional license {x} is copyleft")
        if stray:
            rep.errors.append(f"{label}: used_under {c['used_under']!r} mentions "
                              f"{', '.join(stray)}, which the license expression "
                              f"{c['license']!r} does not contain")
            continue
        accepted = set(exc.get("accepted", [])) | additional if exc else set()
        bad_ids = [x for x in spdx.license_ids(declared.tree) if x not in ALLOWED
                   and x not in ALLOWED_EXCEPTIONS and x not in accepted]
        if bad_ids:
            rep.errors.append(f"{label}: used_under relies on {', '.join(bad_ids)}, which is "
                              "neither allowed nor 'accepted' in an EXCEPTIONS entry")
            continue
        if exc and set(dleaves) - additional != set(chosen.split(" AND ")):
            rep.errors.append(f"{label}: used_under {c['used_under']!r} differs from "
                              f"EXCEPTIONS {exc.get('id')} ({chosen!r})")
            continue
        chosen = c["used_under"]  # an explicit, valid choice recorded in manual.json
        entries: List[TextEntry] = []
        bad = False
        for t in c["texts"]:
            rel = t.get("path", "")
            p = (root / rel).resolve()
            if not rel or not p.is_file() or not p.is_relative_to((root / "licenses").resolve()):
                rep.errors.append(f"{label}: text {rel!r} does not exist under licenses/")
                bad = True
                continue
            raw = p.read_text(encoding="utf-8")
            if not t.get("title"):
                rep.errors.append(f"{label}: text {rel!r} has no title")
                bad = True
            entries.append(TextEntry(t.get("title", rel), texts.normalize_newlines(raw), True))
        if bad:
            continue
        findings: List[Finding] = []
        copyright = [x for x in c["copyright"] if isinstance(x, str) and x.strip()]
        for line in copyright:
            if texts.has_template(line):
                rep.errors.append(f"{label}: copyright line {line!r} is an unfilled template")
        if not copyright:
            findings.append(Finding("missing-copyright", "manual.json lists no copyright line"))
        findings += open_findings(c["name"], c["version"], c["license"], label, ctx)
        applied = resolve_reviews(c["name"], c["version"], c["license"], label, findings, ctx)
        for lic in chosen.split(" AND "):
            rep.used[lic] += 1
        review = "; ".join(filter(None, [c.get("review", "")] + [
            f"{e.get('id')}: {e.get('reason', '')}" for e in ([exc] if exc else []) + applied]))
        out.append(finish_component(ctx, {
            "name": c["name"],
            "version": c["version"],
            "license": c["license"],
            "used_under": c["used_under"],
            "url": c["url"],
            "platforms": [p for p in PLATFORM_ORDER if p in plats],
            "linkage": c["linkage"],
            "copyright": copyright,
            "note": c["note"],
            "review": review,
        }, entries))
    return toolchain, out


# ------------------------------------------------------------------ inventory
def build(packages: List[dict], manual: dict, rustc: Optional[str], ctx: Context) -> dict:
    components = []
    versions: Dict[str, List[str]] = {}
    for pkg in packages:
        versions.setdefault(pkg["name"], []).append(pkg["version"])
        comp = crate_component(pkg, ctx)
        if comp is not None:
            components.append(comp)
    toolchain, manual_comps = manual_components(manual, rustc, ctx)
    by_key = {(c["name"], c["version"]): c for c in components}
    for c in manual_comps:
        if c["version"] not in versions.get(c["name"], []):
            versions.setdefault(c["name"], []).append(c["version"])
        twin = by_key.get((c["name"], c["version"]))
        if twin is None:
            components.append(c)
        else:
            merge_twin(twin, c, ctx)
    stale_entries(ctx, versions)
    components.sort(key=lambda c: (c["name"].lower(), c["version"], c["linkage"]))
    # Renumber texts in component order so the output is stable.
    order: List[int] = []
    for c in components:
        for t in c["texts"]:
            if t["id"] not in order:
                order.append(t["id"])
    remap = {old: new for new, old in enumerate(order)}
    for c in components:
        for t in c["texts"]:
            t["id"] = remap[t["id"]]
    return {
        "schema": SCHEMA,
        "generated_by": "scripts/third_party.py",
        "spdx_license_list": ctx.ids.version,
        "toolchain": toolchain,
        "texts": [ctx.texts[i] for i in order],
        "components": components,
    }


def merge_twin(crate: dict, manual: dict, ctx: Context) -> None:
    """One component for a crate Asbrun links that the Rust std also links (manual.json)."""
    label = f"{crate['name']} {crate['version']}"
    if crate["license"] != manual["license"]:
        ctx.report.errors.append(
            f"{label}: Cargo metadata says {crate['license']!r} but manual.json says "
            f"{manual['license']!r}; fix manual.json")
        return
    crate["platforms"] = [p for p in PLATFORM_ORDER
                          if p in crate["platforms"] or p in manual["platforms"]]
    crate["copyright"] += [x for x in manual["copyright"] if x not in crate["copyright"]]
    have_ids = {t["id"] for t in crate["texts"]}
    for t in manual["texts"]:
        if t["id"] not in have_ids:
            crate["texts"].append(t)
            have_ids.add(t["id"])
    extra = (f"Also linked into the binaries by the Rust standard library "
             f"(linkage {manual['linkage']}) on {', '.join(manual['platforms'])}.")
    if manual["used_under"] != crate["used_under"]:
        extra += (f" manual.json records {manual['used_under']} for the std copy; Asbrun "
                  f"relies on {crate['used_under']} for both copies (an alternative of the same "
                  "expression; its text is included).")
    if manual.get("note"):
        extra += f" {manual['note']}"
    crate["note"] = " ".join(filter(None, [crate.get("note", ""), extra]))
    if manual.get("review"):
        crate["review"] = "; ".join(filter(None, [crate.get("review", ""), manual["review"]]))


def make_context(tables: Optional[Tables] = None) -> Context:
    return Context(tables or Tables(), spdx.default_list(),
                   texts.Identifier.from_dirs([SPDX_DIR, REFERENCE_DIR]))


def collect(fetch: bool = True, tables: Optional[Tables] = None) -> Tuple[dict, Report]:
    ctx = make_context(tables)
    rustc = None
    try:
        rustc = rustc_version()
    except PolicyError as err:
        ctx.report.errors.append(str(err))
    if not MANUAL.is_file() and rustc:
        if ensure_manual_placeholder(MANUAL, rustc):
            print(f"note: wrote a placeholder {MANUAL.relative_to(ROOT).as_posix()}",
                  file=sys.stderr)
    try:
        manual = load_manual(MANUAL)
    except PolicyError as err:
        ctx.report.errors.append(str(err))
        manual = {"toolchain": {}, "components": []}
    doc = build(cargo_packages(fetch), manual, rustc, ctx)
    return doc, ctx.report


def dumps(doc: dict) -> str:
    return json.dumps(doc, indent=1, ensure_ascii=False) + "\n"


# ---------------------------------------------------------------- text output
def crate_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^\s*version\s*=\s*"([^"]+)"', text, re.M)
    return m.group(1) if m else "?"


def platform_components(doc: dict, platform: str) -> List[dict]:
    comps = [c for c in doc["components"] if not c.get("platforms") or platform in c["platforms"]]
    return sorted(comps, key=lambda c: (c["name"].lower(), c["version"], c.get("linkage", "")))


def notices_text(doc: dict, platform: str) -> str:
    """Plain-text notices for one platform.

    Per component: "<name> <version> — <license>", then "Used under: …",
    "Linkage: …", the URL, the note, the copyright lines, and the texts."""
    texts_ = doc["texts"]
    comps = platform_components(doc, platform)
    app_license = texts.normalize_newlines(
        (ROOT / "LICENSE").read_text(encoding="utf-8")).rstrip()
    bar, thin = "=" * 78, "-" * 78
    out = [f"Asbrun {crate_version()} — {REPOSITORY_URL}\n{bar}\n\n{app_license}\n"]
    out.append(f"\n{bar}\nThird-party software ({len(comps)} components, {platform})\n{bar}\n")
    for c in comps:
        out.append(f"\n{c['name']} {c['version']} — {c['license']}\n")
        if c.get("used_under"):
            out.append(f"Used under: {c['used_under']}\n")
        if c.get("linkage"):
            out.append(f"Linkage: {c['linkage']}\n")
        if c.get("url"):
            out.append(f"{c['url']}\n")
        if c.get("note"):
            out.append(f"{c['note']}\n")
        for line in c.get("copyright", []):
            out.append(f"{line}\n")
        if c.get("review"):
            out.append(f"Review: {c['review']}\n")
        for t in c.get("texts", []):
            out.append(f"\n--- {t['title']} ---\n{texts_[t['id']].rstrip()}\n")
        out.append(f"\n{thin}\n")
    return "".join(out)


def write(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(content)


def summary(doc: dict, report: Report) -> str:
    comps = doc["components"]
    counts = ", ".join(
        f"{p} {sum(1 for c in comps if p in c['platforms'])}" for p in PLATFORM_ORDER)
    lines = [f"{len(comps)} components ({counts}), {len(doc['texts'])} distinct texts"]
    link = Counter(c["linkage"] for c in comps)
    lines.append("linkage: " + ", ".join(f"{k} {v}" for k, v in sorted(link.items())))
    used = ", ".join(f"{k} {v}" for k, v in sorted(report.used.items(), key=lambda x: (-x[1], x[0])))
    lines.append(f"used under: {used}")
    if report.standard_texts:
        lines.append("standard SPDX texts added (crate ships none): " + ", ".join(
            f"{k} {v}" for k, v in sorted(report.standard_texts.items())))
    if report.excluded:
        lines.append("directories excluded from scanning (never reach the binaries): " +
                     ", ".join(f"{k}/ in {v} crates" for k, v in sorted(report.excluded.items())))
    for title, items in (("exceptions", report.exceptions), ("reviews applied", report.reviews),
                         ("bundled third-party material", report.bundled),
                         ("native code / build scripts (NATIVE_REVIEW)", report.native),
                         ("libraries loaded from the OS at runtime (not distributed)",
                          sorted(set(report.os_runtime))),
                         ("deprecated SPDX ids", report.deprecated)):
        lines.append(f"{title} ({len(items)}):")
        lines += [f"  - {x}" for x in items]
    return "\n".join(lines)


def manual_review_text(report: Report) -> str:
    if not report.unresolved:
        return ""
    lines = ["", "=" * 78, f"MANUAL REVIEW REQUIRED ({len(report.unresolved)} items)", "=" * 78]
    for label, f in report.unresolved:
        lines.append(f"  - {label}: [{f.code}] {f.message}")
    lines.append("Resolve each item by checking the files named, then add a REVIEW entry "
                 "(scripts/licensing/reviews.py) with the exact crate, version, license and "
                 "finding code, or fix the cause.")
    return "\n".join(lines)


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true",
                      help="fail if third_party/notices.json is out of date or anything is "
                           "unresolved")
    mode.add_argument("--text", nargs=2, metavar=("PLATFORM", "OUT"),
                      help="write the plain-text notices for windows, macos or linux")
    mode.add_argument("--sbom", nargs=2, metavar=("PLATFORM", "OUT"),
                      help="write an SPDX 2.3 JSON SBOM for windows, macos or linux")
    ap.add_argument("--no-fetch", action="store_true", help="skip `cargo fetch --locked`")
    args = ap.parse_args(argv)

    if args.text or args.sbom:
        platform, out = args.text or args.sbom
        if platform not in PLATFORMS:
            ap.error(f"platform must be one of {', '.join(PLATFORMS)}")
        doc = json.loads(NOTICES.read_text(encoding="utf-8"))
        if doc.get("schema") != SCHEMA or not doc.get("components"):
            print(f"error: {NOTICES.relative_to(ROOT).as_posix()} is empty or not schema "
                  f"{SCHEMA}; regenerate it", file=sys.stderr)
            return 1
        if args.text:
            write(Path(out), notices_text(doc, platform))
        else:
            write(Path(out), sbom.dumps(sbom.build(
                doc, platform, platform_components(doc, platform), app_version=crate_version(),
                app_license_text=(ROOT / "LICENSE").read_text(encoding="utf-8"),
                repository=REPOSITORY_URL, checksums=lock_checksums(ROOT / "Cargo.lock"),
                created=sbom.created_timestamp(ROOT))))
        print(f"wrote {out}")
        return 0

    doc, report = collect(fetch=not args.no_fetch)
    rel = NOTICES.relative_to(ROOT).as_posix()
    if report.errors:
        print(f"error: license policy violations ({len(report.errors)}):\n  - " +
              "\n  - ".join(report.errors), file=sys.stderr)
        print(manual_review_text(report), file=sys.stderr)
        return 1
    content = dumps(doc)
    status = 0
    if args.check:
        current = NOTICES.read_bytes().decode("utf-8") if NOTICES.is_file() else ""
        if current != content:
            print(f"error: {rel} is out of date; run `python scripts/third_party.py` and commit "
                  "the result", file=sys.stderr)
            status = 1
        else:
            print(f"{rel} is up to date")
    else:
        write(NOTICES, content)
        print(f"wrote {rel} ({len(content.encode('utf-8'))} bytes)")
    print(summary(doc, report))
    if report.unresolved:
        print(manual_review_text(report), file=sys.stderr)
        status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
