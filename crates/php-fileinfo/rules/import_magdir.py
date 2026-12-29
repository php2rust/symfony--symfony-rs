"""Copies the rules of the `file` project for `pure-magic`.

    python -I import_magdir.py .../file/magic/Magdir magdir

Use the tag of the `file` version that PHP contains (PHP 8.4: FILE5_45).
README.md lists the changes that this script makes.
"""

import pathlib
import re
import sys

# not a known test of pure-magic
WITHOUT = {"der"}
# file name: what is replaced, how often, and the new text. README.md says why.
CHANGES = {
    "commands": [(r"0\tsearch/64\t--TEST--\n(>.*\n)*(!:.*\n)*", 1, "")],
    "c-lang": [
        (
            r"(\(\.\*\[\\n\]\*\)\*\\\\\}\(;\)\?\$)(.*\n!:strength) \+ 13",
            1,
            r"\1(\\n[^\\n]?|[^\\n]){0,16}\\\\z\2 + 13",
        )
    ],
    "fortran": [
        (
            r"!\\\^\[\^Cc\\ \\t\]\.\*\$",
            1,
            r"\\\\A([Cc\\ \\t].*(\\n|\\\\z))+\\\\z",
        )
    ],
    "modem": [
        (
            r">>>>>>>>-0\toffset\t\t!32034\traw G3",
            1,
            r">>>>>>>>8\tubequad\tx\n>\g<0>",
        )
    ],
}


def main() -> None:
    source, target = map(pathlib.Path, sys.argv[1:3])
    for old in target.iterdir():
        old.unlink()
    for path in sorted(source.iterdir()):
        if path.name in WITHOUT:
            continue
        data = path.read_bytes()
        try:
            text = data.decode()
        except UnicodeDecodeError:
            text = data.decode("latin-1")
        text = text.replace("\tustring", "\tstring")
        for pattern, expected, new in CHANGES.get(path.name, []):
            text, count = re.subn(pattern, new, text)
            assert count == expected, (path.name, pattern, count)
        (target / path.name).write_text(text, encoding="utf-8", newline="\n")


main()
