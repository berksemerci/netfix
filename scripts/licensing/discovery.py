"""Safe recursive scan of a crate's source directory.

* Symbolic links are never followed (they are reported for review).
* Directories that never reach a binary (``tests``, ``benches``, ``examples``,
  ``.github``, ``target``, ``fuzz``, ``.git`` at the crate root) are skipped,
  and every skipped directory is recorded in ``Scan.excluded``.
* License-like files (see ``license_category``) bigger than ``MAX_TEXT_BYTES``,
  binary or not valid UTF-8 are never dropped silently: they are reported in
  ``Scan.problems`` and end up on the manual review list.
* Native sources/binaries and source-file copyright / license headers are
  collected for review.
"""

from __future__ import annotations

import os
import posixpath
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import List, Optional, Tuple

from . import texts

MAX_TEXT_BYTES = 512 * 1024
EXCLUDED_ROOT_DIRS = ("tests", "benches", "examples", ".github", "target", "fuzz", ".git")

CODE_EXT = {
    ".rs", ".toml", ".lock", ".orig", ".json", ".yml", ".yaml", ".py", ".sh", ".ps1", ".bat",
    ".c", ".h", ".cc", ".cpp", ".cxx", ".hpp", ".m", ".mm", ".s", ".asm", ".js", ".ts",
    ".html", ".css", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".ico", ".bin", ".gz", ".zip",
    ".a", ".lib", ".dll", ".so", ".dylib", ".o", ".obj", ".ttf", ".otf", ".woff", ".woff2",
    ".wgsl", ".glsl", ".hlsl", ".metal", ".spv", ".xml", ".in", ".pc", ".cmake",
}
FONT_EXT = {".ttf", ".otf", ".woff", ".woff2"}

NATIVE_SOURCE_EXT = {".c", ".cc", ".cpp", ".cxx", ".m", ".mm", ".s", ".asm"}  # .S via lower()
NATIVE_HEADER_EXT = {".h", ".hh", ".hpp", ".hxx"}
NATIVE_BINARY_EXT = {".a", ".lib", ".o", ".obj", ".dll", ".so", ".dylib"}

# Source files whose comments are scanned for copyright / license headers.
HEADER_SCAN_EXT = {
    ".rs", ".c", ".cc", ".cpp", ".cxx", ".h", ".hh", ".hpp", ".hxx", ".m", ".mm", ".s", ".asm",
    ".wgsl", ".glsl", ".hlsl", ".metal", ".frag", ".vert", ".comp",
}
_COMMENT_START = re.compile(r"^\s*(?://|/\*|\*|#(?!\[)|;|--)")
_SPDX_ID = re.compile(r"SPDX-License-Identifier:\s*(.+?)\s*(?:\*/)?\s*$")
_LICENSED_UNDER = re.compile(r"\b(?:Licensed|Released|Distributed|Available)\s+under\b", re.I)

_LICENSE_NAME = re.compile(r"licen[cs]e|copying|notice|copyright", re.I)
_LICENSE_PREFIX = re.compile(r"^(?:authors|ofl|ufl)", re.I)
_LICENSE_DIR = re.compile(r"^licen[cs]es?$|^licen[cs]e", re.I)


def license_category(name: str) -> str:
    """Category of a license-like file name: notice, copyright, authors or license."""
    up = name.upper()
    if up.startswith("NOTICE"):
        return "notice"
    if up.startswith("COPYRIGHT"):
        return "copyright"
    if up.startswith("AUTHORS"):
        return "authors"
    return "license"


@dataclass
class LicenseFile:
    rel: str          # path relative to the crate root, '/' separated
    path: Path
    category: str     # license | notice | copyright | authors
    text: str = ""    # decoded text (empty when it could not be read)


@dataclass
class Header:
    rel: str
    line: int
    kind: str         # copyright | spdx | licensed-under
    text: str


@dataclass
class Scan:
    files: List[LicenseFile] = field(default_factory=list)
    problems: List[Tuple[str, str, str]] = field(default_factory=list)  # (code, rel, message)
    excluded: List[str] = field(default_factory=list)
    native_sources: List[str] = field(default_factory=list)
    native_headers: List[str] = field(default_factory=list)
    native_binaries: List[str] = field(default_factory=list)
    build_rs: bool = False
    headers: List[Header] = field(default_factory=list)


def read_license_file(path: Path, rel: str, scan: Scan) -> Optional[str]:
    try:
        size = path.stat().st_size
    except OSError as err:
        scan.problems.append(("unreadable", rel, f"cannot stat {rel}: {err}"))
        return None
    if size > MAX_TEXT_BYTES:
        scan.problems.append(("oversize", rel, f"{rel} is {size} bytes (> {MAX_TEXT_BYTES}); "
                                               "not read, review it by hand"))
        return None
    try:
        raw = path.read_bytes()
    except OSError as err:
        scan.problems.append(("unreadable", rel, f"cannot read {rel}: {err}"))
        return None
    if b"\0" in raw:
        scan.problems.append(("binary", rel, f"{rel} looks binary (NUL bytes); review it"))
        return None
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        scan.problems.append(("undecodable", rel, f"{rel} is not valid UTF-8; review it"))
        return None


def _scan_headers(path: Path, rel: str, scan: Scan) -> None:
    try:
        raw = path.read_bytes()
    except OSError as err:
        scan.problems.append(("unreadable", rel, f"cannot read {rel}: {err}"))
        return
    if b"Copyright" not in raw and b"COPYRIGHT" not in raw and b"copyright" not in raw \
            and b"SPDX-License-Identifier" not in raw and b"icensed under" not in raw \
            and b"\xc2\xa9" not in raw:
        return
    text = raw.decode("utf-8", errors="replace")
    for no, line in enumerate(text.splitlines(), 1):
        if not _COMMENT_START.match(line):
            continue
        m = _SPDX_ID.search(line)
        if m:
            scan.headers.append(Header(rel, no, "spdx", m.group(1)))
            continue
        cand = texts.notice(line)
        if cand is not None:
            scan.headers.append(Header(rel, no, "copyright", cand))
            continue
        if _LICENSED_UNDER.search(line):
            scan.headers.append(Header(rel, no, "licensed-under", line.strip(" /*#;!-\t")))


def scan_crate(crate_dir: Path, license_file: Optional[str] = None,
               header_scan: bool = True) -> Scan:
    scan = Scan()
    crate_dir = Path(crate_dir)
    scan.build_rs = (crate_dir / "build.rs").is_file()
    fonts_by_dir = {}
    seen = set()
    for dirpath, dirnames, filenames in os.walk(crate_dir, followlinks=False):
        d = Path(dirpath)
        rel_dir = d.relative_to(crate_dir).as_posix()
        rel_dir = "" if rel_dir == "." else rel_dir
        keep = []
        for name in sorted(dirnames):
            sub = d / name
            rel = f"{rel_dir}/{name}" if rel_dir else name
            if sub.is_symlink():
                scan.problems.append(("symlink", rel, f"{rel}/ is a symbolic link (not "
                                                      "followed); review it"))
            elif not rel_dir and name in EXCLUDED_ROOT_DIRS:
                scan.excluded.append(rel + "/")
            else:
                keep.append(name)
        dirnames[:] = keep
        in_license_dir = any(_LICENSE_DIR.match(part) for part in Path(rel_dir).parts)
        fonts = {Path(n).stem for n in filenames if Path(n).suffix.lower() in FONT_EXT}
        fonts_by_dir[rel_dir] = fonts
        for name in sorted(filenames):
            p = d / name
            rel = f"{rel_dir}/{name}" if rel_dir else name
            if p.is_symlink():
                scan.problems.append(("symlink", rel, f"{rel} is a symbolic link (not "
                                                      "followed); review it"))
                continue
            ext = Path(name).suffix
            low = ext.lower()
            if low in NATIVE_SOURCE_EXT:
                scan.native_sources.append(rel)
            elif low in NATIVE_HEADER_EXT:
                scan.native_headers.append(rel)
            elif low in NATIVE_BINARY_EXT:
                scan.native_binaries.append(rel)
            if header_scan and (low in HEADER_SCAN_EXT or ext == ".S"):
                _scan_headers(p, rel, scan)
            companion = low == ".txt" and Path(name).stem in fonts
            licensey = (_LICENSE_NAME.search(name) or _LICENSE_PREFIX.match(name)
                        or name.upper().endswith(".LICENSE"))
            # REUSE copyright metadata (https://reuse.software): .reuse/dep5, REUSE.toml.
            reuse = rel == ".reuse/dep5" or rel == "REUSE.toml"
            if low in CODE_EXT and not name.upper().endswith(".LICENSE") and not reuse:
                continue
            if not (licensey or companion or in_license_dir or reuse):
                continue
            seen.add(rel)
            text = read_license_file(p, rel, scan)
            category = "copyright" if reuse else license_category(name)
            if text is not None and not text.strip():
                scan.problems.append(("empty", rel, f"{rel} is empty"))
                text = None
            scan.files.append(LicenseFile(rel, p, category, text or ""))
    if license_file:
        rel = posixpath.normpath(Path(license_file).as_posix())
        p = crate_dir / rel
        if rel.startswith("../") or rel == ".." or posixpath.isabs(rel):
            scan.problems.append(("license-file-outside", rel,
                                  f"Cargo license-file {license_file} points outside the crate"))
        elif rel not in seen:
            if p.is_file() and not p.is_symlink():
                text = read_license_file(p, rel, scan)
                scan.files.append(LicenseFile(rel, p, "license", text or ""))
            else:
                scan.problems.append(("license-file-missing", rel,
                                      f"Cargo license-file {rel} not found in the crate"))
    scan.files.sort(key=lambda f: f.rel)
    for lst in (scan.native_sources, scan.native_headers, scan.native_binaries, scan.excluded):
        lst.sort()
    return scan
