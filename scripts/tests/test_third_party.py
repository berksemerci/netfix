"""Tests for scripts/third_party.py and scripts/licensing/*.

    python -m unittest discover -s scripts/tests -v

No network, no cargo: crates are small directories built in a temporary
directory (license texts come from licenses/ and scripts/tests/fixtures/).
"""

from __future__ import annotations

import io
import json
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))

import third_party as tp  # noqa: E402
from licensing import discovery, sbom, spdx, texts  # noqa: E402

LICENSES = tp.SPDX_DIR
FIXTURES = Path(__file__).resolve().parent / "fixtures"
CHECKSUM = "ab" * 32


def std(ident: str) -> str:
    return (LICENSES / f"{ident}.txt").read_text(encoding="utf-8")


def mit(holder: str = "2020 Jane Doe") -> str:
    return std("MIT").replace("<year> <copyright holders>", holder)


_IDENTIFIER = None


def identifier() -> texts.Identifier:
    global _IDENTIFIER
    if _IDENTIFIER is None:
        _IDENTIFIER = texts.Identifier.from_dirs([LICENSES, tp.REFERENCE_DIR])
    return _IDENTIFIER


class CrateTest(unittest.TestCase):
    """Builds fake crates in a temp dir and runs the inventory on them."""

    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="tp-test-"))

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def crate(self, name: str, version: str = "1.0.0", license: str = "MIT",
              files: dict = None, features=(), authors=(), **extra) -> dict:
        d = self.tmp / f"{name}-{version}"
        d.mkdir(parents=True)
        (d / "Cargo.toml").write_text(f'[package]\nname = "{name}"\n', encoding="utf-8")
        for rel, content in (files or {}).items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(content, encoding="utf-8")
        pkg = {"name": name, "version": version, "license": license,
               "manifest_path": str(d / "Cargo.toml"), "authors": list(authors),
               "_features": sorted(features), "_platforms": {"linux"},
               "_checksum": CHECKSUM, "_fixture": True, "targets": [], "dependencies": [],
               "repository": f"https://example.invalid/{name}"}
        pkg.update(extra)
        return pkg

    def ctx(self, **tables) -> tp.Context:
        t = tp.Tables(exceptions=tables.get("exceptions", []), review=tables.get("review", []),
                      native=tables.get("native", []), bundled=tables.get("bundled", []),
                      open=tables.get("open", []), notes={})
        return tp.Context(t, spdx.default_list(), identifier())

    def run_one(self, pkg: dict, **tables):
        ctx = self.ctx(**tables)
        doc = tp.build([pkg], {"toolchain": {"rustc": "1.0.0"}, "components": []}, "1.0.0", ctx)
        return doc, ctx.report

    def codes(self, report) -> list:
        return [f.code for _, f in report.unresolved]


# --------------------------------------------------------------------- SPDX
class SpdxParserTest(unittest.TestCase):
    def ok(self, expr: str, canonical: str = None):
        e = spdx.parse(expr)
        self.assertEqual(e.canonical, canonical or expr)
        return e

    def test_valid_mit(self):
        self.assertEqual(self.ok("MIT").tree, ("lic", "MIT", False, None))

    def test_valid_or(self):
        self.assertEqual(self.ok("MIT OR Apache-2.0").tree[0], "or")

    def test_valid_and(self):
        self.assertEqual(spdx.license_ids(self.ok("MIT AND Unicode-3.0").tree),
                         ["MIT", "Unicode-3.0"])

    def test_with_exception(self):
        e = self.ok("Apache-2.0 WITH LLVM-exception")
        self.assertEqual(e.tree, ("lic", "Apache-2.0", False, "LLVM-exception"))

    def test_nested_parentheses_and_precedence(self):
        e = self.ok("(MIT OR Apache-2.0) AND (BSD-3-Clause OR Zlib)")
        self.assertEqual(e.tree[0], "and")
        self.assertEqual([c[0] for c in e.tree[1]], ["or", "or"])
        # AND binds tighter than OR.
        e = spdx.parse("MIT OR Apache-2.0 AND Zlib")
        self.assertEqual(e.tree[0], "or")
        self.assertEqual(e.tree[1][1][0], "and")
        # WITH binds tightest.
        e = spdx.parse("Apache-2.0 WITH LLVM-exception OR MIT")
        self.assertEqual(e.tree[1][0], ("lic", "Apache-2.0", False, "LLVM-exception"))

    def test_plus_and_refs(self):
        self.assertTrue(spdx.parse("GPL-2.0-or-later OR Apache-2.0+").tree[1][1][2])
        self.ok("LicenseRef-Foo OR DocumentRef-x:LicenseRef-Bar")

    def test_legacy_slash_only_when_allowed(self):
        self.assertEqual(spdx.parse("MIT/Apache-2.0", legacy_slash=True).canonical,
                         "MIT OR Apache-2.0")
        with self.assertRaises(spdx.SpdxError):
            spdx.parse("MIT/Apache-2.0")

    def test_invalid(self):
        for bad in ("MIT OR", "(MIT", "MIT WITH", "MIT WITH Foo-exception", "MIT & Apache-2.0",
                    "MIT)", "OR MIT", "MIT AND AND Zlib", "mit", "MIT or Zlib",
                    "(MIT OR Zlib) WITH LLVM-exception", "LLVM-exception", "MIT WITH Zlib",
                    "", "Foo-1.0"):
            with self.subTest(expr=bad), self.assertRaises(spdx.SpdxError):
                spdx.parse(bad)

    def test_deprecated_flagged(self):
        self.assertEqual(spdx.parse("GPL-2.0").deprecated, ["GPL-2.0"])

    def test_copyleft_classification(self):
        for ident in ("GPL-2.0-only", "LGPL-2.1-or-later", "AGPL-3.0-only", "MPL-2.0",
                      "EPL-2.0", "CDDL-1.0", "EUPL-1.2", "OSL-3.0", "SSPL-1.0", "CPAL-1.0"):
            self.assertTrue(spdx.is_copyleft(ident), ident)
        for ident in ("MIT", "Apache-2.0", "BSD-3-Clause", "Zlib", "ISC", "Unicode-3.0"):
            self.assertFalse(spdx.is_copyleft(ident), ident)


# ------------------------------------------------------------------ policy
class PolicyTest(CrateTest):
    def test_choice_is_deterministic(self):
        cases = {
            "Apache-2.0 OR MIT": "MIT",
            "Zlib OR Apache-2.0": "Apache-2.0",
            "Zlib OR BSD-3-Clause": "BSD-3-Clause",
            "MIT AND Unicode-3.0": "MIT AND Unicode-3.0",
            "(MIT OR Apache-2.0) AND (BSD-3-Clause OR Zlib)": "MIT AND BSD-3-Clause",
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT": "MIT",
            "Apache-2.0 WITH LLVM-exception": "Apache-2.0 WITH LLVM-exception",
        }
        for expr, used in cases.items():
            ctx = self.ctx()
            res = tp.apply_policy("x", "1.0.0", expr, False, "x", ctx)
            self.assertIsNotNone(res, (expr, ctx.report.errors))
            self.assertEqual(res[1], used, expr)

    def test_gpl_and_lgpl_fail(self):
        for expr in ("GPL-3.0-only", "LGPL-2.1-or-later", "MIT AND LGPL-2.1-only"):
            ctx = self.ctx()
            self.assertIsNone(tp.apply_policy("x", "1.0.0", expr, False, "x", ctx), expr)
            self.assertIn("copyleft", ctx.report.errors[0])

    def test_unknown_or_unlisted_license_next_to_allowed_alternative_fails(self):
        ctx = self.ctx()
        self.assertIsNone(tp.apply_policy("x", "1.0.0", "MIT OR Beerware", False, "x", ctx))
        self.assertIn("Beerware", ctx.report.errors[0])
        ctx = self.ctx()
        self.assertIsNone(tp.apply_policy("x", "1.0.0", "MIT OR Not-A-License", False, "x",
                                          ctx))
        self.assertIn("unknown SPDX license id", ctx.report.errors[0])
        ctx = self.ctx()
        self.assertIsNone(tp.apply_policy("x", "1.0.0", "MIT OR GPL-2.0-only", False, "x", ctx))

    def test_exception_for_unused_copyleft_alternative(self):
        exc = {"id": "EX", "crate": "x", "version": "1.0.0",
               "license": "Apache-2.0 OR GPL-2.0-only", "used_under": "Apache-2.0",
               "unused": ["GPL-2.0-only"], "accepted": []}
        ctx = self.ctx(exceptions=[exc])
        res = tp.apply_policy("x", "1.0.0", "Apache-2.0 OR GPL-2.0-only", False, "x", ctx)
        self.assertEqual(res[1], "Apache-2.0", ctx.report.errors)

    def test_exception_cannot_rely_on_copyleft(self):
        exc = {"id": "EX", "crate": "x", "version": "1.0.0",
               "license": "Apache-2.0 OR GPL-2.0-only", "used_under": "GPL-2.0-only",
               "unused": [], "accepted": ["GPL-2.0-only"]}
        ctx = self.ctx(exceptions=[exc])
        self.assertIsNone(tp.apply_policy("x", "1.0.0", "Apache-2.0 OR GPL-2.0-only", False,
                                          "x", ctx))
        self.assertTrue(any("copyleft" in e for e in ctx.report.errors))

    def test_exception_with_changed_version_fails(self):
        exc = {"id": "EX", "crate": "selfish", "version": "1.0.0",
               "license": "Apache-2.0 OR GPL-2.0-only", "used_under": "Apache-2.0",
               "unused": ["GPL-2.0-only"], "accepted": []}
        pkg = self.crate("selfish", "1.1.0", "Apache-2.0 OR GPL-2.0-only",
                         {"LICENSE-APACHE": std("Apache-2.0")}, authors=["A"])
        _, rep = self.run_one(pkg, exceptions=[exc])
        self.assertTrue(any("not on the allow list" in e for e in rep.errors), rep.errors)
        self.assertTrue(any("EX is for selfish 1.0.0" in e and "re-review" in e
                            for e in rep.errors), rep.errors)

    def test_exception_with_changed_expression_fails(self):
        exc = {"id": "EX", "crate": "selfish", "version": "1.0.0",
               "license": "Apache-2.0 OR GPL-2.0-only", "used_under": "Apache-2.0",
               "unused": ["GPL-2.0-only"], "accepted": []}
        ctx = self.ctx(exceptions=[exc])
        tp.apply_policy("selfish", "1.0.0", "Apache-2.0 OR GPL-3.0-only", False, "s", ctx)
        self.assertTrue(any("no longer matches" in e for e in ctx.report.errors))


# ---------------------------------------------------------------- texts
class TextTest(unittest.TestCase):
    def test_isc_vs_0bsd(self):
        isc = std("ISC").replace("<year> <copyright holders>", "2015, Jane Doe")
        zero = (FIXTURES / "0bsd-with-copyright.txt").read_text(encoding="utf-8")
        self.assertEqual(identifier().identify(isc).ids, ["ISC"])
        self.assertEqual(identifier().identify(zero).ids, ["0BSD"])

    def test_mit_vs_mit0_and_concatenation(self):
        both = mit() + "\n\n" + std("Apache-2.0")
        self.assertEqual(sorted(identifier().identify(both).ids), ["Apache-2.0", "MIT"])
        self.assertEqual(identifier().identify(mit() + "\n" + mit()).ids, ["MIT"])

    def test_apache_with_llvm_exception(self):
        text = std("Apache-2.0") + "\n---- LLVM Exceptions ----\n" + std("LLVM-exception")
        self.assertEqual(identifier().identify(text).ids, ["Apache-2.0", "LLVM-exception"])

    def test_copyright_lines_and_templates(self):
        real, templ = texts.copyright_lines(
            "Copyright (c) 2019 Real Person\n"
            "copyright notice, this list of conditions\n"
            "THE COPYRIGHT HOLDERS AND CONTRIBUTORS\n"
            "Copyright (c) <year> <copyright holders>\n"
            "Copyright [yyyy] [name of copyright owner]\n"
            "Copyright {year} {fullname}\n"
            "   (c) You must retain all notices\n"
            "// Copyright 2018 The Foo Authors.\n"
            "SPDX-FileCopyrightText: 2020 Bar\n")
        self.assertEqual(real, ["Copyright (c) 2019 Real Person",
                                "Copyright 2018 The Foo Authors.",
                                "SPDX-FileCopyrightText: 2020 Bar"])
        self.assertEqual(len(templ), 3)


# ------------------------------------------------------------- components
class ComponentTest(CrateTest):
    def test_valid_mit_crate(self):
        pkg = self.crate("good", files={"LICENSE": mit()})
        doc, rep = self.run_one(pkg)
        self.assertEqual(rep.errors, [])
        self.assertEqual(rep.unresolved, [])
        c = doc["components"][0]
        self.assertEqual((c["used_under"], c["linkage"]), ("MIT", "static"))
        self.assertEqual(c["copyright"], ["Copyright (c) 2020 Jane Doe"])
        self.assertEqual(doc["schema"], 2)

    def test_missing_copyright_goes_to_review(self):
        pkg = self.crate("anon", license="MIT OR Apache-2.0",
                         files={"LICENSE-APACHE": std("Apache-2.0")}, authors=["Ann <a@x>"])
        doc, rep = self.run_one(pkg)
        self.assertIn("missing-copyright", self.codes(rep))
        self.assertIn("Ann <a@x>", rep.unresolved[0][1].message)
        self.assertEqual(doc["components"][0]["copyright"], [])
        # A REVIEW entry with the exact key resolves it and is recorded.
        review = {"id": "RV", "crate": "anon", "version": "1.0.0",
                  "license": "MIT OR Apache-2.0", "findings": ["missing-copyright"],
                  "reason": "checked LICENSE-APACHE"}
        doc, rep = self.run_one(pkg, review=[review])
        self.assertEqual((rep.errors, rep.unresolved), ([], []))
        self.assertIn("RV: checked", doc["components"][0]["review"])

    def test_unfilled_template_goes_to_review(self):
        pkg = self.crate("tmpl", files={"LICENSE": std("MIT")})
        doc, rep = self.run_one(pkg)
        self.assertEqual(self.codes(rep), ["missing-copyright"])
        self.assertIn("unfilled template", rep.unresolved[0][1].message)
        self.assertNotIn("<year>", " ".join(doc["components"][0]["copyright"]))

    def test_copyright_from_source_header_when_license_has_none(self):
        pkg = self.crate("hdr", files={"LICENSE": std("MIT"),
                                       "src/lib.rs": "// Copyright 2021 The hdr Authors.\n"})
        doc, rep = self.run_one(pkg)
        self.assertEqual(rep.unresolved, [])
        self.assertEqual(doc["components"][0]["copyright"], ["Copyright 2021 The hdr Authors."])

    def test_foreign_header_is_reported(self):
        pkg = self.crate("own", files={"LICENSE": mit("2020 Own Author"),
                                       "src/lib.rs": "// Copyright 2010 Other Corp.\n"},
                         authors=["Own Author"])
        _, rep = self.run_one(pkg)
        self.assertEqual(self.codes(rep), ["header-copyright:other corp"])

    def test_apache_notice_file_is_included(self):
        pkg = self.crate("noticed", license="Apache-2.0", files={
            "LICENSE": std("Apache-2.0"),
            "NOTICE": "Noticed\nCopyright 2022 Noticed Inc.\n",
            "third_party/lib/NOTICE.txt": "Copyright 2001 Lib Ltd.\n"})
        doc, rep = self.run_one(pkg)
        titles = [t["title"] for t in doc["components"][0]["texts"]]
        self.assertIn("NOTICE", titles)
        self.assertIn("NOTICE (third_party/lib/NOTICE.txt)", titles)
        self.assertIn("Copyright 2022 Noticed Inc.", doc["components"][0]["copyright"])

    def test_license_file_in_nested_dir_found(self):
        pkg = self.crate("nested", files={"LICENSE": mit(),
                                          "vendor/zlib/LICENSE": std("Zlib"),
                                          "tests/data/LICENSE": std("ISC")})
        scan = discovery.scan_crate(Path(pkg["manifest_path"]).parent)
        self.assertEqual([f.rel for f in scan.files], ["LICENSE", "vendor/zlib/LICENSE"])
        self.assertEqual(scan.excluded, ["tests/"])
        _, rep = self.run_one(pkg)
        self.assertEqual(self.codes(rep), ["text-mismatch:vendor/zlib/LICENSE:Zlib"])

    def test_cargo_license_file_and_oversize(self):
        pkg = self.crate("big", files={"LICENSE": mit(), "doc/TERMS.txt": mit("2001 X")},
                         license_file="doc/TERMS.txt")
        big = Path(pkg["manifest_path"]).parent / "COPYING"
        big.write_text("x" * (discovery.MAX_TEXT_BYTES + 1), encoding="utf-8")
        scan = discovery.scan_crate(big.parent, "doc/TERMS.txt")
        self.assertIn("doc/TERMS.txt", [f.rel for f in scan.files])
        self.assertIn(("oversize", "COPYING"), [(c, r) for c, r, _ in scan.problems])

    def test_shipped_gpl_text_fails_without_review(self):
        pkg = self.crate("sneaky", files={"LICENSE": mit(),
                                          "src/vendored/COPYING": (
                                              tp.REFERENCE_DIR / "GPL-2.0-only.txt").read_text(
                                              encoding="utf-8")})
        _, rep = self.run_one(pkg)
        self.assertTrue(any("GPL-2.0-only text" in e for e in rep.errors), rep.errors)

    def test_native_review_and_feature_change(self):
        pkg = self.crate("nat", files={"LICENSE": mit(), "build.rs": "fn main() {}\n",
                                       "csrc/shim.c": "int x;\n"}, features=["a"])
        _, rep = self.run_one(pkg)
        self.assertTrue(any("NATIVE_REVIEW" in e and '"features": ["a"]' in e
                            for e in rep.errors), rep.errors)
        entry = {"id": "NR", "crate": "nat", "version": "1.0.0", "license": "MIT",
                 "features": ["a"], "checksum": CHECKSUM, "reaches_binary": [],
                 "os_runtime": ["libfoo (dlopen)"], "reason": "build.rs checked"}
        _, rep = self.run_one(pkg, native=[entry])
        self.assertEqual(rep.errors, [])
        self.assertEqual(rep.os_runtime, ["libfoo (dlopen) (via nat 1.0.0)"])
        pkg["_features"] = ["a", "b"]
        _, rep = self.run_one(pkg, native=[entry])
        self.assertTrue(any("no longer matches" in e and "features" in e for e in rep.errors))
        pkg["_features"] = ["a"]
        pkg["_checksum"] = "cd" * 32
        _, rep = self.run_one(pkg, native=[entry])
        self.assertTrue(any("checksum" in e for e in rep.errors))

    def test_stale_entries_fail(self):
        pkg = self.crate("good", files={"LICENSE": mit()})
        review = {"id": "RV", "crate": "gone", "version": "1.0.0", "license": "MIT",
                  "findings": ["missing-copyright"], "reason": "x"}
        _, rep = self.run_one(pkg, review=[review])
        self.assertTrue(any("matches no component" in e for e in rep.errors))
        review = {"id": "RV", "crate": "good", "version": "1.0.0", "license": "MIT",
                  "findings": ["missing-copyright"], "reason": "x"}
        _, rep = self.run_one(pkg, review=[review])
        self.assertTrue(any("no longer occurs" in e for e in rep.errors), rep.errors)

    def test_open_question_stays_unresolved(self):
        pkg = self.crate("good", files={"LICENSE": mit()})
        q = {"id": "Q1", "crate": "good", "version": "1.0.0", "license": "MIT",
             "question": "is X allowed?"}
        _, rep = self.run_one(pkg, open=[q])
        self.assertEqual(self.codes(rep), ["open:Q1"])


# ----------------------------------------------------------- manual.json
class ManualTest(CrateTest):
    def manual(self, **over) -> dict:
        lic = self.tmp / "licenses"
        lic.mkdir(exist_ok=True)
        (lic / "MIT.txt").write_text(mit("2014 Std"), encoding="utf-8")
        comp = {"name": "std", "version": "1.0.0", "license": "MIT OR Apache-2.0",
                "used_under": "MIT", "url": "https://example.invalid", "platforms": ["linux"],
                "linkage": "toolchain-static", "copyright": ["Copyright (c) 2014 Std"],
                "note": "", "texts": [{"title": "LICENSE-MIT", "path": "licenses/MIT.txt"}]}
        comp.update(over)
        return {"toolchain": {"rustc": "1.2.3"}, "components": [comp]}

    def test_valid_manual_component(self):
        ctx = self.ctx()
        tc, comps = tp.manual_components(self.manual(), "1.2.3", ctx, root=self.tmp)
        self.assertEqual(ctx.report.errors, [])
        self.assertEqual((tc["rustc"], comps[0]["linkage"]), ("1.2.3", "toolchain-static"))

    def test_toolchain_change_fails(self):
        ctx = self.ctx()
        tp.manual_components(self.manual(), "1.3.0", ctx, root=self.tmp)
        self.assertIn("Rust toolchain changed (1.2.3 → 1.3.0): re-audit std licenses and "
                      "update third_party/manual.json", ctx.report.errors)

    def test_invalid_manual_fields_fail(self):
        for over, needle in (({"linkage": "dynamic"}, "linkage"),
                             ({"used_under": "Zlib"}, "not a choice"),
                             ({"platforms": ["bsd"]}, "platforms"),
                             ({"texts": [{"title": "x", "path": "licenses/nope.txt"}]},
                              "does not exist"),
                             ({"copyright": ["Copyright (c) <year> <owner>"]}, "template")):
            ctx = self.ctx()
            tp.manual_components(self.manual(**over), "1.2.3", ctx, root=self.tmp)
            self.assertTrue(any(needle in e for e in ctx.report.errors), (over, ctx.report))


# ------------------------------------------------------- check / outputs
class OutputTest(CrateTest):
    def test_check_detects_outdated_inventory(self):
        pkg = self.crate("good", files={"LICENSE": mit()})
        doc, rep = self.run_one(pkg)
        notices = self.tmp / "notices.json"
        notices.write_text(tp.dumps(doc), encoding="utf-8", newline="\n")
        with mock.patch.object(tp, "NOTICES", notices), \
                mock.patch.object(tp, "ROOT", self.tmp), \
                mock.patch.object(tp, "collect", return_value=(doc, rep)):
            out, err = io.StringIO(), io.StringIO()
            with redirect_stdout(out), redirect_stderr(err):
                self.assertEqual(tp.main(["--check", "--no-fetch"]), 0)
            stale = json.loads(tp.dumps(doc))
            stale["components"][0]["version"] = "0.9.0"
            notices.write_text(tp.dumps(stale), encoding="utf-8", newline="\n")
            with redirect_stdout(out), redirect_stderr(err):
                self.assertEqual(tp.main(["--check", "--no-fetch"]), 1)
            self.assertIn("out of date", err.getvalue())
            # Byte-for-byte: CRLF line endings are a difference too.
            notices.write_bytes(tp.dumps(doc).replace("\n", "\r\n").encode("utf-8"))
            with redirect_stdout(out), redirect_stderr(err):
                self.assertEqual(tp.main(["--check", "--no-fetch"]), 1)

    def test_unresolved_review_fails_check(self):
        pkg = self.crate("tmpl", files={"LICENSE": std("MIT")})
        doc, rep = self.run_one(pkg)
        notices = self.tmp / "notices.json"
        notices.write_text(tp.dumps(doc), encoding="utf-8", newline="\n")
        with mock.patch.object(tp, "NOTICES", notices), \
                mock.patch.object(tp, "ROOT", self.tmp), \
                mock.patch.object(tp, "collect", return_value=(doc, rep)):
            err = io.StringIO()
            with redirect_stdout(io.StringIO()), redirect_stderr(err):
                self.assertEqual(tp.main(["--check", "--no-fetch"]), 1)
            self.assertIn("MANUAL REVIEW REQUIRED", err.getvalue())

    def test_sbom_is_deterministic_spdx23(self):
        pkg = self.crate("good", files={"LICENSE": mit()}, license="MIT/Apache-2.0")
        doc, _ = self.run_one(pkg)
        comps = tp.platform_components(doc, "linux")
        args = dict(app_version="9.9.9", app_license_text=mit("2026 NetFix"),
                    repository="https://example.invalid/netfix",
                    checksums={("good", "1.0.0"): CHECKSUM}, created="2026-01-01T00:00:00Z")
        a = sbom.dumps(sbom.build(doc, "linux", comps, **args))
        self.assertEqual(a, sbom.dumps(sbom.build(doc, "linux", comps, **args)))
        d = json.loads(a)
        self.assertEqual(d["spdxVersion"], "SPDX-2.3")
        root, good = d["packages"]
        self.assertEqual((root["name"], root["versionInfo"]), ("netfix", "9.9.9"))
        self.assertEqual(good["licenseDeclared"], "MIT OR Apache-2.0")
        self.assertEqual(good["licenseConcluded"], "MIT")
        self.assertEqual(good["checksums"][0]["checksumValue"], CHECKSUM)
        self.assertIn({"spdxElementId": root["SPDXID"], "relationshipType": "CONTAINS",
                       "relatedSpdxElement": good["SPDXID"]}, d["relationships"])
        with mock.patch.dict("os.environ", {"SOURCE_DATE_EPOCH": "86400"}):
            self.assertEqual(sbom.created_timestamp(), "1970-01-02T00:00:00Z")

    def test_text_output_lists_used_under_copyright_and_linkage(self):
        pkg = self.crate("good", files={"LICENSE": mit()}, license="MIT OR Apache-2.0")
        doc, _ = self.run_one(pkg)
        (self.tmp / "LICENSE").write_text("MIT License\n", encoding="utf-8")
        (self.tmp / "Cargo.toml").write_text('version = "1.0.0"\n', encoding="utf-8")
        with mock.patch.object(tp, "ROOT", self.tmp):
            text = tp.notices_text(doc, "linux")
        self.assertIn("good 1.0.0 — MIT OR Apache-2.0\nUsed under: MIT\nLinkage: static\n", text)
        self.assertIn("Copyright (c) 2020 Jane Doe\n", text)


if __name__ == "__main__":
    unittest.main()
