"""Tests for scripts/verify_package.py and scripts/check_linkage.py.

    python -m unittest discover -s scripts/tests -v

The archives are tiny packages generated in a temporary directory.
"""

from __future__ import annotations

import io
import json
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import check_linkage  # noqa: E402
import verify_package  # noqa: E402

VERSION = "1.2.3"
LICENSE = b"MIT License\n\nCopyright (c) Asbrun\n"
NOTICES = f"Asbrun {VERSION} — https://example.invalid/asbrun\n=====\n".encode()


def layout(platform: str) -> dict:
    """path -> (bytes, unix mode) of a complete package."""
    files = {"LICENSE": (LICENSE, 0o644), "THIRD_PARTY_NOTICES.txt": (NOTICES, 0o644),
             "README.md": (b"# Asbrun\n", 0o644)}
    for exe in verify_package.EXECUTABLES[platform]:
        files[exe] = (b"\x7fbinary", 0o755)
    if platform == "macos":
        files["Asbrun.app/Contents/Resources/LICENSE"] = (LICENSE, 0o644)
        files["Asbrun.app/Contents/Resources/THIRD_PARTY_NOTICES.txt"] = (NOTICES, 0o644)
    return files


def write_zip(path: Path, files: dict, prefix: str = "") -> Path:
    with zipfile.ZipFile(path, "w") as zf:
        for name, (data, mode) in files.items():
            info = zipfile.ZipInfo(prefix + name)
            info.create_system = 3
            info.external_attr = (0o100000 | mode) << 16
            zf.writestr(info, data)
    return path


def write_tar(path: Path, files: dict, prefix: str = "") -> Path:
    with tarfile.open(path, "w:gz") as tf:
        for name, (data, mode) in files.items():
            info = tarfile.TarInfo(prefix + name)
            info.size, info.mode = len(data), mode
            tf.addfile(info, io.BytesIO(data))
    return path


class VerifyPackageTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self._tmp.name)

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def name(self, platform: str, ext: str) -> Path:
        suffix = {"windows": "windows-x86_64", "linux": "linux-x86_64",
                  "macos": "macos-universal"}[platform]
        return self.dir / f"asbrun-{VERSION}-{suffix}.{ext}"

    # ---------------------------------------------------------------- complete packages
    def test_windows_zip_at_root(self):
        z = write_zip(self.name("windows", "zip"), layout("windows"))
        self.assertEqual(verify_package.verify(z, "windows"), [])

    def test_windows_zip_with_backslashes(self):
        files = {k.replace("/", "\\"): v for k, v in layout("windows").items()}
        z = write_zip(self.name("windows", "zip"), files)
        self.assertEqual(verify_package.verify(z, "windows"), [])

    def test_linux_tar_with_top_dir(self):
        t = write_tar(self.name("linux", "tar.gz"), layout("linux"), f"asbrun-{VERSION}-linux/")
        self.assertEqual(verify_package.verify(t, "linux"), [])

    def test_macos_zip_with_top_dir(self):
        z = write_zip(self.name("macos", "zip"), layout("macos"), "asbrun/")
        self.assertEqual(verify_package.verify(z, "macos"), [])

    def test_main_exit_codes(self):
        good = write_zip(self.name("windows", "zip"), layout("windows"))
        self.assertEqual(verify_package.main([str(good), "windows"]), 0)
        files = layout("windows")
        del files["LICENSE"]
        bad = write_zip(self.dir / "asbrun-1.2.3-windows-x86_64-bad.zip", files)
        self.assertEqual(verify_package.main([str(bad), "windows", "--version", VERSION]), 1)

    # ---------------------------------------------------------------- failures
    def test_missing_files_are_all_reported(self):
        files = layout("linux")
        del files["LICENSE"], files["asbrun"]
        t = write_tar(self.name("linux", "tar.gz"), files, "pkg/")
        problems = verify_package.verify(t, "linux")
        self.assertIn("missing LICENSE", problems)
        self.assertIn("missing asbrun", problems)

    def test_macos_requires_notices_inside_app(self):
        files = layout("macos")
        del files["Asbrun.app/Contents/Resources/THIRD_PARTY_NOTICES.txt"]
        z = write_zip(self.name("macos", "zip"), files, "pkg/")
        self.assertEqual(verify_package.verify(z, "macos"),
                         ["missing Asbrun.app/Contents/Resources/THIRD_PARTY_NOTICES.txt"])

    def test_macos_app_copy_must_match(self):
        files = layout("macos")
        files["Asbrun.app/Contents/Resources/LICENSE"] = (b"other\n", 0o644)
        z = write_zip(self.name("macos", "zip"), files, "pkg/")
        self.assertEqual(len(verify_package.verify(z, "macos")), 1)

    def test_notices_for_wrong_version(self):
        files = layout("windows")
        files["THIRD_PARTY_NOTICES.txt"] = (b"Asbrun 1.2.30 \xe2\x80\x94 x\n", 0o644)
        z = write_zip(self.name("windows", "zip"), files)
        problems = verify_package.verify(z, "windows")
        self.assertEqual(len(problems), 1)
        self.assertIn("another version", problems[0])

    def test_empty_license(self):
        files = layout("windows")
        files["LICENSE"] = (b"  \n", 0o644)
        z = write_zip(self.name("windows", "zip"), files)
        self.assertEqual(verify_package.verify(z, "windows"), ["LICENSE is empty"])

    def test_linux_executable_bit(self):
        files = layout("linux")
        files["asbrun"] = (b"\x7fELF", 0o644)
        t = write_tar(self.name("linux", "tar.gz"), files, "pkg/")
        self.assertEqual(len(verify_package.verify(t, "linux")), 1)

    def test_version_from_name(self):
        m = verify_package.NAME_RE.match("asbrun-0.6.0-rc.1-windows-x86_64.zip")
        self.assertEqual(m.group("version"), "0.6.0-rc.1")
        m = verify_package.NAME_RE.match("asbrun-0.6.0-macos-universal.zip")
        self.assertEqual(m.group("version"), "0.6.0")

    def test_not_an_archive(self):
        p = self.dir / "asbrun-1.2.3-windows-x86_64.zip"
        p.write_bytes(b"not a zip")
        self.assertEqual(len(verify_package.verify(p, "windows")), 1)

    # ---------------------------------------------------------------- SBOM
    def sbom(self, **doc) -> Path:
        base = {"spdxVersion": "SPDX-2.3", "packages": [
            {"name": "asbrun", "versionInfo": VERSION}, {"name": "anyhow", "versionInfo": "1.0.0"}]}
        base.update(doc)
        p = self.dir / "sbom.spdx.json"
        p.write_text(json.dumps(base), encoding="utf-8")
        return p

    def test_sbom_ok(self):
        z = write_zip(self.name("windows", "zip"), layout("windows"))
        self.assertEqual(verify_package.verify(z, "windows", sbom=self.sbom()), [])

    def test_sbom_wrong_version(self):
        p = self.sbom(packages=[{"name": "asbrun", "versionInfo": "0.0.1"}, {"name": "x"}])
        self.assertEqual(len(verify_package.verify_sbom(p, VERSION)), 1)

    def test_sbom_wrong_spec(self):
        self.assertEqual(len(verify_package.verify_sbom(self.sbom(spdxVersion="SPDX-2.2"),
                                                        VERSION)), 1)


class CheckLinkageParsersTest(unittest.TestCase):
    def test_objdump_pe(self):
        out = ("The Import Tables\n\tDLL Name: KERNEL32.dll\n\tDLL Name: msvcrt.dll\n"
               "\tDLL Name: kernel32.dll\n\tDLL Name: libwinpthread-1.dll\n")
        deps = check_linkage.parse_objdump_pe(out)
        self.assertEqual(deps, ["KERNEL32.dll", "msvcrt.dll", "libwinpthread-1.dll"])
        self.assertEqual(check_linkage.disallowed("windows", deps), ["libwinpthread-1.dll"])

    def test_dumpbin(self):
        out = ("Dump of file asbrun.exe\n\nFile Type: EXECUTABLE IMAGE\n\n"
               "  Image has the following dependencies:\n\n    WLANAPI.dll\n    KERNEL32.dll\n"
               "    VCRUNTIME140.dll\n    api-ms-win-crt-runtime-l1-1-0.dll\n\n"
               "  Image has the following delay load dependencies:\n\n    foo.dll\n\n"
               "  Summary\n\n        1000 .data\n")
        deps = check_linkage.parse_dumpbin(out)
        self.assertEqual(deps, ["WLANAPI.dll", "KERNEL32.dll", "VCRUNTIME140.dll",
                                "api-ms-win-crt-runtime-l1-1-0.dll", "foo.dll"])
        self.assertEqual(check_linkage.disallowed("windows", deps), ["foo.dll"])

    def test_readelf(self):
        out = (" 0x0000000000000001 (NEEDED)             Shared library: [libgcc_s.so.1]\n"
               " 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]\n"
               " 0x0000000000000001 (NEEDED)             Shared library: [libX11.so.6]\n")
        deps = check_linkage.parse_readelf(out)
        self.assertEqual(check_linkage.disallowed("linux", deps), ["libX11.so.6"])

    def test_otool(self):
        out = ("asbrun (architecture x86_64):\n"
               "\t/System/Library/Frameworks/AppKit.framework/Versions/C/AppKit "
               "(compatibility version 45.0.0, current version 2487.0.0)\n"
               "\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1.0.0)\n"
               "asbrun (architecture arm64):\n"
               "\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1.0.0)\n"
               "\t@rpath/libfoo.dylib (compatibility version 1.0.0, current version 1.0.0)\n")
        deps = check_linkage.parse_otool(out)
        self.assertEqual(len(deps), 3)
        self.assertEqual(check_linkage.disallowed("macos", deps), ["@rpath/libfoo.dylib"])


if __name__ == "__main__":
    unittest.main()
