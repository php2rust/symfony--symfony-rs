<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# The rules of libmagic

`magdir` holds the rules of the [`file`](https://github.com/file/file)
project at the tag `FILE5_45`, the version in PHP 8.4. Their licence is in
[`COPYING`](COPYING) (BSD-2-Clause). They become a part of the program when
the crate is compiled.

`python -I import_magdir.py …/file/magic/Magdir magdir` copies them with these changes:

- all files are UTF-8 (three are Latin-1 in the project);
- `der` is absent: `pure-magic` does not have its test;
- `ustring` is `string`, the only name that `pure-magic` knows;
- `commands`: the rule "PHP core test" is absent. PHP does not use it for
  `.phpt` files;
- `c-lang`: the rule for a C++ class ends near the end of the text. PHP's
  regular expressions stop at a limit when more text follows, and there is
  no match;
- `fortran`: the first test has no `!`. `pure-magic` ignores the `!` of a
  `regex`;
- `modem`: a test that the bytes exist. In `pure-magic`, a test with `!` is
  true for bytes after the end of the file.
