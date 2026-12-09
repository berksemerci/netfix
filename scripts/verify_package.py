#!/usr/bin/env python3
"""Verify that a Asbrun release package carries its license notices.

    python scripts/verify_package.py <archive> <windows|linux|macos>
        [--version X.Y.Z] [--sbom asbrun-<version>-<platform>.spdx.json]

Opens the .zip / .tar.gz and requires LICENSE, THIRD_PARTY_NOTICES.txt,
README.md and the executables. On macOS, LICENSE and THIRD_PARTY_NOTICES.txt
must also be inside Asbrun.app/Contents/Resources/ (identical copies), so the
app keeps its notices when it is dragged out of the archive. The notices must
name the package version. With --sbom, the SPDX file must be SPDX 2.3 JSON and
describe Asbrun at that version. Exits 1 listing every problem.

The files may sit at the archive root or under one top-level directory. The
version defaults to the one in the archive name (asbrun-<version>-<platform>...).

Python 3.9+, standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tarfile
import zipfile
from pathlib import Path
from typing import Dict, List, Optional

NOTICES = "THIRD_PARTY_NOTICES.txt"
COMMON = ["LICENSE", NOTICES, "README.md"]
EXECUTABLES = {
    "windows": ["asbrun-gui.exe", "asbrun.exe"],
    "linux": ["asbrun-gui", "asbrun"],
    "macos": ["Asbrun.app/Contents/MacOS/asbrun-gui", "asbrun"],
}
APP_RESOURCES = "Asbrun.app/Contents/Resources/"
NAME_RE = re.compile(r"^asbrun-(?P<version>\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.+-]*?)?)-"
                     r"(?:windows|linux|macos)[-.]")


class Entry:
    def __init__(self, data: Optional[bytes], mode: Optional[int]) -> None:
        self.data = data  # None for directories / links
        self.mode = mode  # unix permission bits when the archive records them


def read_archive(path: Path) -> Dict[str, Entry]:
    entries: Dict[str, Entry] = {}
    name = path.name.lower()
    if name.endswith(".zip"):
        with zipfile.ZipFile(path) as zf:
            for info in zf.infolist():
                n = info.filename.replace("\\", "/")
                unix = info.external_attr >> 16 if info.create_system == 3 else 0
                is_dir = info.is_dir() or n.endswith("/")
                is_link = unix and (unix & 0o170000) == 0o120000
                data = None if is_dir or is_link else zf.read(info)
                entries[n.rstrip("/")] = Entry(data, (unix & 0o777) if unix else None)
    elif name.endswith((".tar.gz", ".tgz")):
        with tarfile.open(path, "r:gz") as tf:
            for m in tf.getmembers():
                n = m.name.replace("\\", "/")
                if n.startswith("./"):
                    n = n[2:]
                data = tf.extractfile(m).read() if m.isfile() else None
                entries[n.rstrip("/")] = Entry(data, m.mode & 0o777)
    else:
        raise ValueError(f"{path}: not a .zip or .tar.gz archive")
    return entries


def package_root(entries: Dict[str, Entry]) -> str:
    """'' when LICENSE is at the archive root, else '<top-level dir>/'."""
    if "LICENSE" in entries:
        return ""
    tops = {n.split("/", 1)[0] for n in entries if n}
    if len(tops) == 1:
        return tops.pop() + "/"
    return ""


def verify(archive: Path, platform: str, version: Optional[str] = None,
           sbom: Optional[Path] = None) -> List[str]:
    problems: List[str] = []
    if version is None:
        m = NAME_RE.match(archive.name)
        if not m:
            return [f"{archive.name}: cannot read the version from the file name; pass --version"]
        version = m.group("version")
    try:
        entries = read_archive(archive)
    except (OSError, ValueError, zipfile.BadZipFile, tarfile.TarError) as exc:
        return [f"{archive}: cannot open archive: {exc}"]

    root = package_root(entries)

    def get(rel: str) -> Optional[Entry]:
        return entries.get(root + rel)

    required = COMMON + EXECUTABLES[platform]
    if platform == "macos":
        required += [APP_RESOURCES + "LICENSE", APP_RESOURCES + NOTICES]
    for rel in required:
        e = get(rel)
        if e is None or e.data is None:
            problems.append(f"missing {rel}")
        elif not e.data.strip():
            problems.append(f"{rel} is empty")

    for rel in EXECUTABLES[platform]:
        e = get(rel)
        if e is not None and e.data is not None and e.mode is not None and platform != "windows" \
                and not e.mode & 0o111:
            problems.append(f"{rel} is not executable (mode {oct(e.mode)})")

    notices = get(NOTICES)
    if notices is not None and notices.data:
        text = notices.data.decode("utf-8", errors="replace")
        first = next((line for line in text.splitlines() if line.strip()), "")
        if not re.search(rf"(?<![\w.]){re.escape(version)}(?![\w.])", first):
            problems.append(f"{NOTICES} is for another version (first line: {first.strip()!r}, "
                            f"expected {version})")

    if platform == "macos":
        for rel in ("LICENSE", NOTICES):
            top, inner = get(rel), get(APP_RESOURCES + rel)
            if top and inner and top.data is not None and inner.data is not None \
                    and top.data != inner.data:
                problems.append(f"{APP_RESOURCES}{rel} differs from the top-level {rel}")

    if sbom is not None:
        problems += verify_sbom(sbom, version)
    return problems


def verify_sbom(path: Path, version: str) -> List[str]:
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return [f"{path.name}: cannot read SPDX JSON: {exc}"]
    problems = []
    if doc.get("spdxVersion") != "SPDX-2.3":
        problems.append(f"{path.name}: spdxVersion is {doc.get('spdxVersion')!r}, expected SPDX-2.3")
    pkgs = doc.get("packages") or []
    if not any(p.get("name", "").lower() == "asbrun" and p.get("versionInfo") == version
               for p in pkgs if isinstance(p, dict)):
        problems.append(f"{path.name}: no package 'asbrun' with versionInfo {version}")
    if len(pkgs) < 2:
        problems.append(f"{path.name}: lists no third-party packages")
    return problems


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("archive", type=Path)
    ap.add_argument("platform", choices=sorted(EXECUTABLES))
    ap.add_argument("--version", help="package version (default: from the archive name)")
    ap.add_argument("--sbom", type=Path, help="SPDX JSON file to check as well")
    args = ap.parse_args(argv)
    problems = verify(args.archive, args.platform, args.version, args.sbom)
    if problems:
        print(f"{args.archive.name}: package verification FAILED", file=sys.stderr)
        for p in problems:
            print(f"  - {p}", file=sys.stderr)
        return 1
    print(f"{args.archive.name}: LICENSE, {NOTICES}, README.md and executables present"
          + (" (also in Asbrun.app/Contents/Resources)" if args.platform == "macos" else "")
          + (", SBOM ok" if args.sbom else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
