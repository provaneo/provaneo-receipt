#!/usr/bin/env python3
"""Refuse release notes whose prose is wrapped.

GitHub keeps the line breaks of a release body, though it ignores them in a README. So
notes wrapped at eighty characters render as a narrow column down the left with half the
page empty, which is how all eleven releases of this repository looked until they were
rewritten on 24 December 2026. Nothing about that is visible in the source, and an editor
that wraps at eighty characters will put it back without anyone noticing.

So: a paragraph must be one line. Two non-blank lines of prose in a row is the fault.
Code blocks are not prose and are left alone, and a line that begins a markdown
construct is the start of its own and not a continuation of the line above.

Usage: unwrapped-notes.py <file>...
"""
import re
import sys

FENCE = re.compile(r"^\s*(```|~~~)")
STARTS_A_CONSTRUCT = re.compile(
    r"""^\s*(
        [-*+]\s | \d+[.)]\s | \#{1,6}\s | > | \|
      | (-{3,}|\*{3,}|_{3,})\s*$
    )""",
    re.VERBOSE,
)


def wrapped_lines(text: str) -> list[tuple[int, str]]:
    found, in_code, previous_was_prose = [], False, False
    for number, line in enumerate(text.replace("\r\n", "\n").split("\n"), start=1):
        if FENCE.match(line):
            in_code = not in_code
            previous_was_prose = False
            continue
        if in_code or not line.strip():
            previous_was_prose = False
            continue
        if STARTS_A_CONSTRUCT.match(line):
            previous_was_prose = True
            continue
        if previous_was_prose:
            found.append((number, line.strip()))
        previous_was_prose = True
    return found


def main() -> int:
    bad = 0
    for path in sys.argv[1:]:
        text = open(path, encoding="utf-8").read()
        found = wrapped_lines(text)
        if not found:
            print(f"{path}: every paragraph is one line.")
            continue
        bad += 1
        print(f"::error title=Wrapped release notes::{path} wraps its prose, so GitHub "
              f"will render it as a narrow column. Join each paragraph into one line.")
        for number, line in found[:10]:
            print(f"  {path}:{number}: {line[:70]}")
        if len(found) > 10:
            print(f"  ... and {len(found) - 10} more")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
