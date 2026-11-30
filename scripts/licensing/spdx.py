"""SPDX license expressions (SPDX 2.3, Annex D).

Grammar implemented (precedence WITH > AND > OR, parentheses group):

    or-expr    = and-expr *( "OR" and-expr )
    and-expr   = with-expr *( "AND" with-expr )
    with-expr  = simple [ "WITH" exception-id ]
    simple     = license-id [ "+" ] / license-ref / "(" or-expr ")"
    license-ref = [ "DocumentRef-" idstring ":" ] "LicenseRef-" idstring

Operators are case-sensitive (upper case only). License and exception ids
must be on the vendored SPDX list (``spdx_ids.json``) in their canonical
spelling; deprecated ids parse but are reported. ``WITH`` applies to a single
license, never to a parenthesized expression.

The legacy crates.io separator "/" (``MIT/Apache-2.0``) means OR and is only
accepted with ``legacy_slash=True`` (Cargo ``license`` metadata).

Tree nodes are tuples:
    ("lic", id, plus, exception_or_None)
    ("and", [children])   ("or", [children])
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence, Tuple

IDS_FILE = Path(__file__).with_name("spdx_ids.json")

_IDSTRING = r"[A-Za-z0-9.\-]+"
_TOKEN = re.compile(
    r"(?P<ws>\s+)"
    r"|(?P<lp>\()|(?P<rp>\))|(?P<slash>/)"
    rf"|(?P<ref>(?:DocumentRef-{_IDSTRING}:)?LicenseRef-{_IDSTRING})(?![A-Za-z0-9.\-:+])"
    rf"|(?P<word>{_IDSTRING})(?P<plus>\+)?(?![A-Za-z0-9.\-:])"
)
OPERATORS = ("AND", "OR", "WITH")


class SpdxError(ValueError):
    pass


class SpdxList:
    """The vendored SPDX license list: ids and deprecation flags."""

    def __init__(self, data: dict) -> None:
        self.version: str = data.get("licenseListVersion", "?")
        self.licenses: Dict[str, bool] = {
            k: bool(v.get("isDeprecated")) for k, v in data["licenses"].items()}
        self.exceptions: Dict[str, bool] = {
            k: bool(v.get("isDeprecated")) for k, v in data["exceptions"].items()}
        self._lower = {k.lower(): k for k in list(self.licenses) + list(self.exceptions)}

    @classmethod
    def load(cls, path: Path = IDS_FILE) -> "SpdxList":
        return cls(json.loads(path.read_text(encoding="utf-8")))

    def canonical(self, ident: str) -> Optional[str]:
        return self._lower.get(ident.lower())


_DEFAULT: Optional[SpdxList] = None


def default_list() -> SpdxList:
    global _DEFAULT
    if _DEFAULT is None:
        _DEFAULT = SpdxList.load()
    return _DEFAULT


class Expression:
    """A parsed, validated expression."""

    def __init__(self, text: str, tree, deprecated: List[str]) -> None:
        self.text = text
        self.tree = tree
        self.deprecated = deprecated

    @property
    def canonical(self) -> str:
        return render(self.tree)

    def leaves(self) -> List[tuple]:
        return leaves(self.tree)

    def __repr__(self) -> str:
        return f"Expression({self.text!r})"


# ---------------------------------------------------------------- tokenizer
def tokenize(expr: str, legacy_slash: bool = False) -> List[Tuple[str, str, int]]:
    """Returns (kind, value, position) tuples. kind: ( ) OP ID REF."""
    out: List[Tuple[str, str, int]] = []
    pos = 0
    while pos < len(expr):
        m = _TOKEN.match(expr, pos)
        if not m or m.end() == pos:
            raise SpdxError(f"invalid character {expr[pos]!r} at position {pos} in {expr!r}")
        kind = m.lastgroup
        if kind == "plus":  # lastgroup is the last *closed* group
            kind = "word"
        if kind == "ws":
            pass
        elif kind == "lp":
            out.append(("(", "(", pos))
        elif kind == "rp":
            out.append((")", ")", pos))
        elif kind == "slash":
            if not legacy_slash:
                raise SpdxError(f"'/' is not an SPDX operator (use OR) in {expr!r}")
            out.append(("OP", "OR", pos))
        elif kind == "ref":
            out.append(("REF", m.group("ref"), pos))
        else:
            word = m.group("word")
            plus = m.group("plus") or ""
            if word in OPERATORS:
                if plus:
                    raise SpdxError(f"'+' after operator {word} in {expr!r}")
                out.append(("OP", word, pos))
            elif word.upper() in OPERATORS:
                raise SpdxError(f"operator {word!r} must be upper case ({word.upper()}) in "
                                f"{expr!r}")
            else:
                out.append(("ID", word + plus, pos))
        pos = m.end()
    return out


# ------------------------------------------------------------------- parser
def parse(expr: str, legacy_slash: bool = False,
          ids: Optional[SpdxList] = None) -> Expression:
    """Parses and validates `expr`; raises SpdxError on any problem."""
    ids = ids or default_list()
    if not isinstance(expr, str) or not expr.strip():
        raise SpdxError("empty license expression")
    toks = tokenize(expr, legacy_slash)
    pos = 0
    deprecated: List[str] = []

    def peek(k: int = 0):
        return toks[pos + k] if pos + k < len(toks) else None

    def take():
        nonlocal pos
        pos += 1
        return toks[pos - 1]

    def where() -> str:
        t = peek()
        return f"at position {t[2]}" if t else "at end"

    def license_leaf(tok) -> tuple:
        kind, value, _ = tok
        if kind == "REF":
            return ("lic", value, False, None)
        plus = value.endswith("+")
        ident = value[:-1] if plus else value
        if ident in ids.licenses:
            if ids.licenses[ident]:
                deprecated.append(ident)
            return ("lic", ident, plus, None)
        if ident in ids.exceptions:
            raise SpdxError(f"{ident!r} is a license exception, not a license, in {expr!r}")
        canon = ids.canonical(ident)
        hint = f" (did you mean {canon!r}?)" if canon and canon in ids.licenses else ""
        raise SpdxError(f"unknown SPDX license id {ident!r}{hint} in {expr!r}")

    def simple():
        tok = peek()
        if tok is None:
            raise SpdxError(f"expression ends where a license was expected in {expr!r}")
        if tok[0] == "(":
            take()
            node = or_expr()
            if peek() is None or peek()[0] != ")":
                raise SpdxError(f"unbalanced parentheses (missing ')' {where()}) in {expr!r}")
            take()
            if peek() is not None and peek()[1] == "WITH" and peek()[0] == "OP":
                raise SpdxError(f"WITH can only follow a single license, not a parenthesized "
                                f"expression, in {expr!r}")
            return node
        if tok[0] in ("ID", "REF"):
            take()
            leaf = license_leaf(tok)
            nxt = peek()
            if nxt is not None and nxt[0] == "OP" and nxt[1] == "WITH":
                take()
                exc = peek()
                if exc is None or exc[0] != "ID":
                    raise SpdxError(f"WITH must be followed by an exception id {where()} in "
                                    f"{expr!r}")
                take()
                if exc[1] not in ids.exceptions:
                    raise SpdxError(f"unknown SPDX license exception {exc[1]!r} in {expr!r}")
                if ids.exceptions[exc[1]]:
                    deprecated.append(exc[1])
                if leaf[1].startswith(("LicenseRef-", "DocumentRef-")):
                    pass  # allowed by the grammar
                leaf = ("lic", leaf[1], leaf[2], exc[1])
            return leaf
        if tok[0] == ")":
            raise SpdxError(f"unbalanced parentheses (unexpected ')' at position {tok[2]}) in "
                            f"{expr!r}")
        raise SpdxError(f"operator {tok[1]} at position {tok[2]} has no left operand in "
                        f"{expr!r}")

    def and_expr():
        items = [simple()]
        while peek() is not None and peek()[0] == "OP" and peek()[1] == "AND":
            take()
            items.append(simple())
        return items[0] if len(items) == 1 else ("and", items)

    def or_expr():
        items = [and_expr()]
        while peek() is not None and peek()[0] == "OP" and peek()[1] == "OR":
            take()
            items.append(and_expr())
        return items[0] if len(items) == 1 else ("or", items)

    tree = or_expr()
    if pos != len(toks):
        tok = toks[pos]
        if tok[0] == ")":
            raise SpdxError(f"unbalanced parentheses (unexpected ')' at position {tok[2]}) in "
                            f"{expr!r}")
        raise SpdxError(f"unexpected {tok[1]!r} at position {tok[2]} in {expr!r}")
    return Expression(expr, flatten(tree), sorted(set(deprecated)))


def flatten(tree):
    """Merges nested and/or nodes of the same kind: (A AND (B AND C)) -> A AND B AND C."""
    if tree[0] == "lic":
        return tree
    kids = []
    for child in (flatten(c) for c in tree[1]):
        if child[0] == tree[0]:
            kids.extend(child[1])
        else:
            kids.append(child)
    return (tree[0], kids)


# ---------------------------------------------------------------- utilities
def leaf_str(leaf: tuple) -> str:
    _, ident, plus, exc = leaf
    s = ident + ("+" if plus else "")
    return f"{s} WITH {exc}" if exc else s


def render(tree, parent: Optional[str] = None) -> str:
    if tree[0] == "lic":
        return leaf_str(tree)
    op = " AND " if tree[0] == "and" else " OR "
    inner = op.join(render(c, tree[0]) for c in tree[1])
    # AND binds tighter than OR: only an OR inside an AND needs parentheses.
    return f"({inner})" if parent == "and" and tree[0] == "or" else inner


def leaves(tree) -> List[tuple]:
    if tree[0] == "lic":
        return [tree]
    return [x for c in tree[1] for x in leaves(c)]


def license_ids(tree) -> List[str]:
    """Every license id (without '+') and exception id mentioned, in order, deduplicated."""
    out: List[str] = []
    for _, ident, _, exc in leaves(tree):
        for x in (ident, exc):
            if x and x not in out:
                out.append(x)
    return out


def satisfied(tree, chosen: Iterable[str]) -> bool:
    """True when using exactly the licenses in `chosen` (leaf strings) satisfies `tree`."""
    chosen = set(chosen)
    if tree[0] == "lic":
        return leaf_str(tree) in chosen
    res = [satisfied(c, chosen) for c in tree[1]]
    return any(res) if tree[0] == "or" else all(res)


def is_conjunction(tree) -> bool:
    """True for a single license or an AND of single licenses (no choice left)."""
    return tree[0] == "lic" or (tree[0] == "and" and all(c[0] == "lic" for c in tree[1]))


def choose(tree, rank) -> Optional[List[str]]:
    """Deterministic choice of licenses satisfying `tree`.

    `rank(leaf)` returns a sortable rank for an acceptable leaf, or None when
    the leaf is not acceptable. For OR, the alternative needing the fewest
    licenses wins, then the best (lowest) ranks; AND needs all parts."""
    if tree[0] == "lic":
        return [leaf_str(tree)] if rank(tree) is not None else None
    picks = [choose(c, rank) for c in tree[1]]
    if tree[0] == "and":
        if any(p is None for p in picks):
            return None
        out: List[str] = []
        for p in picks:
            out.extend(x for x in p if x not in out)
        return out
    options = [p for p in picks if p is not None]
    if not options:
        return None

    def key(option: Sequence[str]):
        ranks = sorted(rank(parse_leaf(x)) for x in option)
        return (len(option), ranks)

    return min(options, key=key)


def parse_leaf(s: str) -> tuple:
    """Inverse of leaf_str for already-validated strings."""
    ident, _, exc = s.partition(" WITH ")
    plus = ident.endswith("+")
    return ("lic", ident[:-1] if plus else ident, plus, exc or None)


# ------------------------------------------------------------ classification
# Licenses with copyleft (reciprocal) or otherwise source-disclosure / network
# terms. Matching is on the id prefix; the list errs on the side of caution.
COPYLEFT_PREFIXES = (
    "GPL", "LGPL", "AGPL", "MPL", "EPL", "CDDL", "SSPL", "EUPL", "OSL", "CPAL", "CPL",
    "CECILL", "CC-BY-SA", "CC-BY-NC-SA", "RPL", "RPSL", "QPL", "MS-RL", "Sleepycat", "NPL",
    "APSL", "ODbL", "GFDL", "SPL", "SISSL", "Motosoto", "Nokia", "eCos", "IPL", "Watcom",
    "RHeCos", "OCCT-PL", "copyleft-next", "Parity", "NGPL", "OSET-PL", "YPL", "Zimbra",
    "Interbase", "SimPL", "ErlPL", "gSOAP",
)


def is_copyleft(ident: str) -> bool:
    if ident.startswith(("LicenseRef-", "DocumentRef-")):
        return False
    return ident.startswith(COPYLEFT_PREFIXES)
