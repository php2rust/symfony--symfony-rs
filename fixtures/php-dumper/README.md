<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# PhpDumperTest fixture

Private workspace crate; MIT. The behaviour tests of upstream's
`Tests/Dumper/PhpDumperTest.php`, run on containers that
`symfony-di-emitter` compiles to Rust at build time. The owner decided
(December 16) that the emitter replaces `PhpDumper`: tests that only
compare the PHP text of a dump are n/a in the manifest, and mixed tests
keep their other assertions.

- `src/scenarios.rs`: one builder per test, as the test builds and
  compiles it before `new PhpDumper($container)`.
- `src/classes.rs`: the fixture classes the containers create, with the
  Rust code of their constructors and methods.
- `build.rs`: compiles each scenario with `compile_container()` into
  `OUT_DIR/<name>.rs` (the container class the test `eval()`s).
- `src/lib.rs`: one module per scenario.
- `tests/data/array.json`: upstream's `Fixtures/array.json`, the file
  `testEnvParameter` reads with `env(json:file:json_file)`.
- `tests/php_dumper_test.rs`: the ported tests. Tests of what the dumper
  refuses call `Graph::from_container_builder()` and
  `compile_container()` themselves.

## Checks

```sh
cargo test -p php-dumper-fixture
```
