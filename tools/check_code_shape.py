#!/usr/bin/env python3
"""Checks that the fact checker stays apart from the reader whose work it checks (ADR-0015).

Of the engine and its rules it may name, outside its tests, only what ENGINE_ALLOWED lists: the shape
of a recording, never a rule or a threshold, which it would then agree with instead of checking.

crates/ct-verify/src may name only the items of `ct_providers` in ALLOWED: how a request is sent and
what can go wrong with it, never a parser, a decoder or a reader. An item that parses an answer would
let one mistake pass on both sides.

(How long a function may be is clippy's `too_many_lines`, its threshold in clippy.toml.)

Run from anywhere: python3 -B tools/check_code_shape.py"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKER = ROOT / "crates" / "ct-verify" / "src"

# Each with its reason. Add one only if it reads nothing out of a source's answer about the chain.
ALLOWED = {
    # The shared HTTP client: pacing, retries, the proxy, the list of requests sent.
    "HttpClient",
    "Transport",
    "RequestList",
    # What can go wrong with a request.
    "ProviderError",
    "Result",
    # The name of the source an answer came from, so a source never checks itself.
    "TRONGRID_HOST",
    # The addresses of other companies' Tron nodes, and which hosts a key is set for (ADR-0179).
    "ALCHEMY_TRON_HOST",
    "ALCHEMY_TRON_URL",
    "ZAN_HOST",
    "ZAN_TRON_URL",
    "HostKeys",
    # What a recording says a source listed (ADR-0118): the claim to check, fields and no parser.
    "TransfersPast",
    # Signing in to Blockstream's keyed host (the accuracy gate): the same requests, with a token.
    "blockstream::BLOCKSTREAM_ENTERPRISE_BASE",
    "blockstream::BlockstreamKeyed",
    "blockstream::blockstream_key_from_env",
}

# The recording to check and the step a check is at.
ENGINE_ALLOWED = {
    "ct_trace": {
        "CheckStep",
        "testing::Recording",
        "account::testing::AccountRecording",
        # A field of that recording (ADR-0150): the lender and the receiver to check, no parser.
        "account::testing::FeeLoanFact",
    },
    "ct_heuristics": set(),
}

# A comment or a literal: what they say names nothing. A raw string before a plain one, a
# character before a lifetime (which stays).
SKIPPED = re.compile(
    r"""//[^\n]*|/\*.*?\*/|\bb?r(?P<h>\#*)".*?"(?P=h)|b?"(?:\\.|[^"\\])*"|b?'(?:\\[^\n]+?|[^\\'\n])'""",
    re.S,
)


def code_only(text):
    """`text` with comments and literals blanked, its lines kept."""
    return SKIPPED.sub(lambda m: re.sub(r"[^\n]", " ", m.group(0)), text)


def expand(path):
    """The items a path names, its braces opened: `a::{b, c::{d, self}}` is a::b, a::c::d, a::c."""
    head, brace, rest = path.partition("{")
    if not brace:
        name = re.sub(r"\s+as\s+\w+$", "", path.strip())
        return [re.sub(r"(::|^)self$", "", name)] if name else []
    inner = rest[: rest.rindex("}")]
    parts, depth, part = [], 0, ""
    for c in inner:
        depth += (c == "{") - (c == "}")
        if c == "," and depth == 0:
            parts.append(part)
            part = ""
        else:
            part += c
    return [item for p in parts + [part] if p.strip() for item in expand(head.strip() + p.strip())]


def named(text, crate="ct_providers"):
    """(line, item) of everything `text` names in `crate`; the crate itself is ''."""
    code = code_only(text)
    found = []
    for m in re.finditer(rf"\b{crate}\b", code):
        line = code.count("\n", 0, m.start()) + 1
        rest = code[m.end():]
        sep = re.match(r"\s*::\s*", rest)
        if not sep:
            found.append((line, ""))
            continue
        rest = rest[sep.end():]
        one = re.match(r"(?:\w+\s*::\s*)*(?:\w+|\*|(?=\{))", rest)
        path = re.sub(r"\s", "", one.group(0)) if one else ""
        rest = rest[one.end():] if one else rest
        if rest.startswith("{"):
            depth, end = 0, 0
            for end, c in enumerate(rest):
                depth += (c == "{") - (c == "}")
                if depth == 0:
                    break
            path += rest[: end + 1]
        found.extend((line, item) for item in expand(path))
    return found


def refused(text):
    """What `text` names in ct_providers that the checker may not. A variant or method of an allowed
    item (`ProviderError::NotHeld`) is that item's."""
    return [(line, item) for line, item in named(text) if not allowed(item, ALLOWED)]


def allowed(item, names):
    parts = item.split("::")
    return any("::".join(parts[:n]) in names for n in range(1, len(parts) + 1))


def borrowed(text):
    """(line, what) of the engine's rules and numbers `text` names outside its tests, which stand last
    in a file and may hold the checker's own copy to the engine's."""
    code = text.split("#[cfg(test)]\nmod ", 1)[0]
    return [
        (line, f"{crate}::{item}")
        for crate, names in ENGINE_ALLOWED.items()
        for line, item in named(code, crate)
        if not allowed(item, names)
    ]


def main():
    files = sorted(CHECKER.rglob("*.rs"))
    if not files:
        sys.exit(f"no Rust files under {CHECKER}")
    bad = 0
    for f in files:
        for line, item in refused(f.read_text(encoding="utf-8")):
            what = f"ct_providers::{item}" if item else "the crate ct_providers itself"
            print(f"{f.relative_to(ROOT)}:{line}: the fact checker names {what}")
            bad += 1
        for line, what in borrowed(f.read_text(encoding="utf-8")):
            print(f"{f.relative_to(ROOT)}:{line}: the fact checker borrows {what} from what it checks")
            bad += 1
    if bad:
        sys.exit(
            "The fact checker reads and parses for itself (ADR-0015). Write the reading again in ct-verify, "
            "or, for an item that parses nothing, add it to ALLOWED in tools/check_code_shape.py with its reason."
        )
    print(f"the fact checker names only the {len(ALLOWED)} allowed items of ct_providers ({len(files)} files)")


if __name__ == "__main__":
    main()
