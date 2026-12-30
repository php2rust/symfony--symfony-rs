<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-rustfony-fileinfo

`finfo` of PHP with `FILEINFO_MIME_TYPE`: the MIME type of a file from its
bytes. The Mime and Console ports use it.

```rust
let of_file: Option<String> = php2rs_rustfony_fileinfo::mime_type(file);
let of_bytes: Option<String> = php2rs_rustfony_fileinfo::buffer_mime_type(b"GIF89a");
```

`None` is PHP's `false`: the file cannot be read.

It is written on [`pure-magic`](https://crates.io/crates/pure-magic), a
libmagic in safe Rust, and the rules of the `file` project at version 5.45,
the version in PHP 8.4 (see [`rules`](rules/README.md)). `pure-magic` has its
own rules in the crate `magic-db`, which are newer and give other types. These
parts are written here, because libmagic does them outside its rules, or
`pure-magic` does not have them:

- an empty file, and a file of one byte;
- what is JSON, NDJSON or CSV;
- texts in UTF-16 and in encodings of one byte;
- binary `OpenPGP` keys.

The tests are in the Mime port: `crates/mime/tests/fileinfo_recorded.rs`
compares the answers with PHP for the files of `upstream/symfony`, for sample
files, and for more than 3,000 short texts.
