"""SPDX 2.3 JSON SBOM for one platform, built from third_party/notices.json.

Deterministic: no random UUIDs. ``documentNamespace`` is derived from the
Asbrun version and the platform; ``creationInfo.created`` comes from
SOURCE_DATE_EPOCH, else the commit time of HEAD, else 1970-01-01.
"""

from __future__ import annotations

import datetime as _dt
import json
import os
import re
import subprocess
from pathlib import Path
from typing import Dict, List, Optional, Tuple

from . import spdx, texts

CRATES_DOWNLOAD = "https://crates.io/api/v1/crates/{name}/{version}/download"


def created_timestamp(repo: Optional[Path] = None) -> str:
    epoch = os.environ.get("SOURCE_DATE_EPOCH", "").strip()
    if not epoch and repo is not None:
        try:
            res = subprocess.run(["git", "log", "-1", "--format=%ct"], cwd=repo,
                                 capture_output=True, text=True, timeout=30)
            if res.returncode == 0:
                epoch = res.stdout.strip()
        except (OSError, subprocess.SubprocessError):
            epoch = ""
    try:
        secs = int(epoch)
    except ValueError:
        secs = 0
    return _dt.datetime.fromtimestamp(secs, _dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _spdx_id(prefix: str, *parts: str) -> str:
    return prefix + re.sub(r"[^A-Za-z0-9.\-]+", "-", "-".join(parts)).strip("-")


def _expression(text: str, legacy: bool) -> str:
    try:
        return spdx.parse(text, legacy_slash=legacy).canonical
    except spdx.SpdxError:
        return "NOASSERTION"


def build(doc: dict, platform: str, components: List[dict], app_version: str,
          app_license_text: str, repository: str,
          checksums: Dict[Tuple[str, str], str], created: str) -> dict:
    root_id = "SPDXRef-Package-asbrun"
    app_copyright, _ = texts.copyright_lines(app_license_text)
    packages = [{
        "SPDXID": root_id,
        "name": "asbrun",
        "versionInfo": app_version,
        "downloadLocation": f"git+{repository}.git",
        "homepage": repository,
        "filesAnalyzed": False,
        "licenseConcluded": "MIT",
        "licenseDeclared": "MIT",
        "copyrightText": "\n".join(app_copyright) or "NOASSERTION",
        "primaryPackagePurpose": "APPLICATION",
    }]
    relationships = [{"spdxElementId": "SPDXRef-DOCUMENT", "relationshipType": "DESCRIBES",
                      "relatedSpdxElement": root_id}]
    refs: List[str] = []
    seen_ids = {root_id}
    for c in components:
        linkage = c.get("linkage", "")
        crate = linkage == "static"
        sid = _spdx_id("SPDXRef-Package-", c["name"], c["version"])
        n = 2
        base = sid
        while sid in seen_ids:
            sid = f"{base}-{n}"
            n += 1
        seen_ids.add(sid)
        declared = _expression(c["license"], legacy=crate)
        concluded = _expression(c.get("used_under") or c["license"], legacy=False)
        for expr in (declared, concluded):
            for ref in re.findall(r"LicenseRef-[A-Za-z0-9.\-]+", expr):
                if ref not in refs:
                    refs.append(ref)
        pkg = {
            "SPDXID": sid,
            "name": c["name"],
            "versionInfo": c["version"],
            "downloadLocation": (CRATES_DOWNLOAD.format(name=c["name"], version=c["version"])
                                 if crate else (c.get("url") or "NOASSERTION")),
            "filesAnalyzed": False,
            "licenseConcluded": concluded,
            "licenseDeclared": declared,
            "copyrightText": "\n".join(c.get("copyright") or []) or "NOASSERTION",
            "comment": f"linkage: {linkage}",
        }
        if c.get("url"):
            pkg["homepage"] = c["url"]
        if crate:
            pkg["externalRefs"] = [{"referenceCategory": "PACKAGE-MANAGER",
                                    "referenceType": "purl",
                                    "referenceLocator": f"pkg:cargo/{c['name']}@{c['version']}"}]
            sha = checksums.get((c["name"], c["version"]))
            if sha:
                pkg["checksums"] = [{"algorithm": "SHA256", "checksumValue": sha}]
        packages.append(pkg)
        relationships.append({"spdxElementId": root_id, "relationshipType": "CONTAINS",
                              "relatedSpdxElement": sid})
    out = {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": f"asbrun-{app_version}-{platform}",
        "documentNamespace": f"{repository}/spdx/asbrun-{app_version}-{platform}",
        "creationInfo": {
            "created": created,
            "creators": ["Tool: asbrun-scripts/third_party.py"],
            "licenseListVersion": ".".join(str(doc.get("spdx_license_list", "")).split(".")[:2])
                                  or "3.29",
        },
        "documentDescribes": [root_id],
        "packages": packages,
        "relationships": relationships,
    }
    if refs:
        out["hasExtractedLicensingInfos"] = [
            {"licenseId": r, "extractedText": "See the license texts of the components that "
                                             "reference it in THIRD_PARTY_NOTICES.txt."}
            for r in refs]
    return out


def dumps(doc: dict) -> str:
    return json.dumps(doc, indent=1, ensure_ascii=False) + "\n"
