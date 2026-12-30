<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-rustfony-tui

An unofficial Rust port of `symfony/tui`: widgets, layout, styles and the
event loop of terminal user interfaces. MIT; Symfony source and tests
copyright Fabien Potencier. Not affiliated with or endorsed by Symfony SAS.

Text is PHP's: bytes, which may hold invalid UTF-8 and ANSI escape
sequences. It travels as `&[u8]` and `Vec<u8>`.

The ported classes are listed in `parity/classes/symfony/tui.tsv` and the
tests in `parity/symfony/tui.tsv` of the
[repository](https://github.com/php2rust/symfony--symfony-rs). The
differences from PHP are in its `docs/differences.md`.
