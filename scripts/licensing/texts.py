"""License texts: normalization, identification and copyright notices.

Identification compares the full normalized text of a file with SPDX
reference texts (``licenses/*.txt``, which are the SPDX texts Asbrun ships,
plus ``scripts/licensing/reference/*.txt`` for ids that are only recognized,
never shipped). Normalization follows the spirit of the SPDX matching
guidelines: case, whitespace, punctuation, bullets and copyright lines are
ignored, "licence" equals "license", and everything after "END OF TERMS AND
CONDITIONS" (the optional Apache/GPL appendix) is dropped.

A file is segmented greedily: the reference that is contained in the text with
the largest number of matched words (and at least ``CONTAINMENT`` of its own
words) is taken, its words are removed, and the search repeats on the rest.
So a file holding MIT followed by Apache-2.0 yields both, ISC is not mistaken
for 0BSD (0BSD's words are a subset of ISC's: ISC matches more words), and the
fraction of words left over is reported.
"""

from __future__ import annotations

import difflib
import hashlib
import re
from collections import Counter
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Tuple

CONTAINMENT = 0.92   # share of a reference's words that must be found in the text
LEFTOVER_LIMIT = 0.20  # more than this share of unexplained words -> review
LEFTOVER_MIN_WORDS = 40

# ------------------------------------------------------------ normalization
def normalize_newlines(text: str) -> str:
    """Line endings, BOM and trailing whitespace; used for the stored texts."""
    text = text.replace("\r\n", "\n").replace("\r", "\n").lstrip("﻿")
    lines = [line.rstrip() for line in text.split("\n")]
    while lines and not lines[0]:
        lines.pop(0)
    return "\n".join(lines).rstrip() + "\n"


_QUOTES = str.maketrans({"‘": "'", "’": "'", "“": '"', "”": '"',
                         "–": "-", "—": "-", " ": " "})
_END_OF_TERMS = re.compile(r"end\s+of\s+terms\s+and\s+conditions", re.I)
_WORD = re.compile(r"[a-z0-9]+")
_EQUIV = {"licence": "license", "licences": "licenses", "licenced": "licensed",
          "licensor": "licensor", "copyright": "copyright"}


def words(text: str, reference: bool = False) -> List[str]:
    """Normalized word list used for identification.

    For a reference text everything after "END OF TERMS AND CONDITIONS" (the
    optional "how to apply" appendix of Apache-2.0 and the GPL family) is
    dropped, so a shipped text matches with or without its appendix; a shipped
    text is never cut, because further licenses may follow (e.g. Apache-2.0
    followed by the LLVM exception)."""
    text = text.translate(_QUOTES)
    m = _END_OF_TERMS.search(text) if reference else None
    if m:
        text = text[:m.start()]
    kept = [line for line in text.splitlines() if notice(line) is None]
    out = []
    for w in _WORD.findall("\n".join(kept).lower()):
        out.append(_EQUIV.get(w, w))
    return out


# ---------------------------------------------------------- copyright lines
_COMMENT = re.compile(r"^[\s#/*;!%|>\-]*")
# Placeholders of license templates that were never filled in.
TEMPLATE = re.compile(
    r"<\s*(?:year|years|yyyy|dates?|copyright\s+holders?|owner|organi[sz]ation|"
    r"name(?:\s+of\s+(?:the\s+)?(?:author|copyright\s+owner|copyright\s+holder))?|"
    r"author|holder|fullname|full\s+name)\s*>"
    r"|\[\s*(?:yyyy|year|years|name\s+of\s+copyright\s+owner|fullname|full\s+name|name|owner|"
    r"copyright\s+holders?|author)\s*\]"
    r"|\{\s*(?:year|yyyy|fullname|name\s+of\s+copyright\s+owner|owner|copyright\s+holders?|"
    r"author|name)\s*\}"
    r"|<\s*Copyright\s+Holder\s*>"
    r"|\byear\s+name\s+of\s+author\b"
    r"|\[\s*copyright\s+holder\s*\]|\[\s*email\s*\]"
    # Upper-case placeholders, e.g. 0BSD's "Copyright (C) YEAR by AUTHOR EMAIL".
    r"|\b(?-i:YEAR|AUTHOR|OWNER|HOLDER|FULLNAME)\b",
    re.I)
COPYRIGHT_LINE = re.compile(r"^(?:copyright\b|\(c\)|©|SPDX-FileCopyrightText:)", re.I)
_MID_COPYRIGHT = re.compile(r"(?:Copyright|COPYRIGHT)\s*(?:\((?:c|C)\)|©|\d{4})")
_NOT_A_NOTICE = re.compile(
    r"^(?:copyright|\(c\)|©)\s*(?:[\"'“”:,.)]|$|notices?\b|holders?\b|owners?\b|"
    r"law\b|laws\b|and\b|or\b|license\b|licen[cs]es?\b|statement\b|protection\b|is\b|"
    r"in\b|of\b|to\b|the\s+(?:copyright|above)|disclaimer\b|claims?\b|interest\b|rights?\b|"
    r"act\b|infringement\b|treaties\b|status\b|permission\b|information\b|file\b|"
    r"assignments?\b|policy\b|header\b|ownership\b|year\b|date\b)", re.I)
# Copyright lines that belong to a license text itself, not to a component.
_LICENSE_AUTHORS = re.compile(r"Free Software Foundation|Mozilla Foundation", re.I)


def _strip_comment(line: str) -> str:
    return _COMMENT.sub("", line).strip()


def notice(line: str) -> Optional[str]:
    """The copyright notice on `line` (verbatim, comment markers removed), or None.

    A notice starts with "Copyright", "(c)", "©" or "SPDX-FileCopyrightText:"
    (after comment markers), or contains "Copyright (c)", "Copyright ©" or
    "Copyright <year>" in running text (then the line from that word on is
    taken). Phrases of license bodies such as "copyright notice" or "COPYRIGHT
    HOLDERS" are not notices; neither are the license authors' own lines
    (e.g. the FSF line at the top of the GPL)."""
    line = _strip_comment(line.translate({0x00a0: 0x20}))
    if not line:
        return None
    if COPYRIGHT_LINE.match(line):
        cand = line
    else:
        m = _MID_COPYRIGHT.search(line)
        if not m:
            return None
        cand = line[m.start():]
    cand = cand.rstrip(" */")
    if cand.startswith("SPDX-FileCopyrightText:"):
        if not cand.split(":", 1)[1].strip():
            return None
    elif re.match(r"Copyright:\s*(?:\d|[A-Z])", cand):
        pass  # Debian copyright-format / REUSE dep5 field "Copyright: <holder>"
    elif _NOT_A_NOTICE.match(cand):
        return None
    elif re.match(r"\(c\)", cand, re.I) and not re.match(r"\(c\)\s*\d", cand, re.I):
        return None  # list item "(c)" of a license body
    if not re.search(r"[A-Za-z0-9]", re.sub(r"^(?:copyright|\(c\)|©)", "", cand,
                                               flags=re.I)):
        return None
    if _LICENSE_AUTHORS.search(cand):
        return None
    return cand


def copyright_lines(text: str) -> Tuple[List[str], List[str]]:
    """(real copyright lines, unfilled template lines), verbatim, in order, deduplicated."""
    real: List[str] = []
    templ: List[str] = []
    for raw in text.splitlines():
        cand = notice(raw)
        if cand is None:
            continue
        target = templ if TEMPLATE.search(cand) else real
        if cand not in target:
            target.append(cand)
    return real, templ


def has_template(text: str) -> bool:
    return bool(TEMPLATE.search(text))


# ----------------------------------------------------------- identification
class Reference:
    def __init__(self, ident: str, text: str) -> None:
        self.id = ident
        self.words = words(text, reference=True)
        self.counts = Counter(self.words)


class Identification:
    def __init__(self, ids: List[str], total: int, leftover: int,
                 scores: Dict[str, float]) -> None:
        self.ids = ids
        self.total = total
        self.leftover = leftover
        self.scores = scores

    @property
    def leftover_share(self) -> float:
        return self.leftover / self.total if self.total else 0.0

    @property
    def unexplained(self) -> bool:
        """Substantial text that matches no reference."""
        return self.leftover >= LEFTOVER_MIN_WORDS and self.leftover_share > LEFTOVER_LIMIT

    def __repr__(self) -> str:
        return f"Identification({self.ids}, leftover {self.leftover}/{self.total})"


class Identifier:
    """Identifies license texts against a set of reference texts."""

    def __init__(self, references: Dict[str, str]) -> None:
        self.refs = [Reference(k, v) for k, v in sorted(references.items())]
        self._cache: Dict[str, Identification] = {}

    @classmethod
    def from_dirs(cls, dirs: Iterable[Path]) -> "Identifier":
        refs: Dict[str, str] = {}
        for d in dirs:
            for path in sorted(Path(d).glob("*.txt")):
                refs.setdefault(path.stem, path.read_text(encoding="utf-8"))
        return cls(refs)

    def identify(self, text: str) -> Identification:
        key = hashlib.sha256(text.encode("utf-8")).hexdigest()
        if key not in self._cache:
            self._cache[key] = self._identify(words(text))
        return self._cache[key]

    def _identify(self, cand: List[str]) -> Identification:
        total = len(cand)
        remaining = list(cand)
        found: List[str] = []
        scores: Dict[str, float] = {}
        while remaining:
            have = Counter(remaining)
            best = None
            for ref in self.refs:
                if not ref.words:
                    continue  # (a reference may match again: files repeat texts)
                # Cheap upper bound first: multiset intersection.
                upper = sum(min(n, have[w]) for w, n in ref.counts.items())
                if upper < CONTAINMENT * len(ref.words):
                    continue
                sm = difflib.SequenceMatcher(None, remaining, ref.words, autojunk=False)
                blocks = sm.get_matching_blocks()
                matched = sum(b.size for b in blocks)
                share = matched / len(ref.words)
                if share < CONTAINMENT:
                    continue
                cand_key = (matched, len(ref.words), ref.id)
                if best is None or cand_key[:2] > best[0][:2]:
                    best = (cand_key, ref, blocks, share)
            if best is None:
                break
            _, ref, blocks, share = best
            if ref.id not in found:
                found.append(ref.id)
            scores[ref.id] = max(scores.get(ref.id, 0.0), round(share, 3))
            used = set()
            for b in blocks:
                used.update(range(b.a, b.a + b.size))
            remaining = [w for i, w in enumerate(remaining) if i not in used]
        return Identification(found, total, len(remaining), scores)


GRANT_WORDS = re.compile(r"permission|granted|redistribut|warrant|liabl|licensor", re.I)


def looks_like_license_terms(text: str) -> bool:
    """True when a text contains grant or disclaimer language (i.e. actual terms)."""
    return bool(GRANT_WORDS.search(text))
