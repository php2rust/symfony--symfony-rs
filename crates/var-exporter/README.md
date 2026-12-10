# Symfony VarExporter

Private workspace crate: a port of the part of `symfony/var-exporter`
v8.1.10 (`e94442cd`), as installed by symfony/demo, that
symfony/asset-mapper uses: `VarExporter::export()` of values without
objects, to write `importmap.php`. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

```rust
use php_value::{PhpArray, Value};
use symfony_var_exporter::VarExporter;

let mut entry = PhpArray::new();
entry.insert("path", Value::from("./assets/app.js"));
let mut map = PhpArray::new();
map.insert("app", Value::Array(entry));
assert_eq!(
    VarExporter::export(&Value::Array(map)).unwrap(),
    "[\n    'app' => ['path' => './assets/app.js'],\n]"
);
```

| Contract | Source | Evidence |
|---|---|---|
| `VarExporter::export()` (and `export_bytes()`, which keeps a string's bytes that are not UTF-8) of null, booleans, integers, floats (`var_export()`), strings (single-quoted; runs of `\0`, `\r`, `\n` and bidirectional controls as double-quoted escapes, a new line after `\n`) and arrays (list keys left out; nested arrays on their own lines; flat arrays on one line up to 20 items, wrapped past that) | `VarExporter.php`, `Internal/Exporter.php` | recorded `var-exporter` (107 values) |
| `php_file`: what `include` of a data file returns (`return` of literals and arrays; other PHP refused with its line and column), and a `Parser` for files of a fixed shape around such values; moved from symfony-asset-mapper so symfony-cache's `PhpArrayAdapter` reads its files with it | none (PHP's syntax for literals) | asset-mapper's `ImportMapConfigReaderTest`, cache's `PhpArrayAdapterTest` |

## Rust shape

- Values are `php_value::Value`. Objects, enums and resources, which
  upstream exports as `\deepclone_from_array(...)` code, are refused with
  an `Error`. `Instantiator`, `Hydrator`, lazy objects and the internal
  object-graph classes are not ported.
