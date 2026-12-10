# Symfony VarExporter

Private workspace crate: a port of the part of `symfony/var-exporter`
v8.1.10 (`e94442cd`), as installed by symfony/demo, that
symfony/asset-mapper and symfony/cache use: `VarExporter::export()`, to
write `importmap.php` and the PHP-file cache pools, with the
`deepclone_to_array()` / `deepclone_from_array()` payload of
`symfony/polyfill-deepclone` v1.44.1 for values with objects. MIT; Symfony source and tests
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
| `VarExporter::export()` of a value with objects: `\deepclone_from_array(<payload>, null, true)` and whether the value is static (`export_static()`); enum cases as `\Class::Case` | `VarExporter.php`, `Internal/Exporter.php` | recorded `var-exporter-objects` (10 values: `stdClass` graphs, shared objects, a class with `__serialize()`/`__unserialize()` holding and held by objects); VarExporterTest's `testExport` fixtures for 15 cases (wakeup, private, readonly, abstract-parent, private-constructor, var-on-sleep, `__serialize`/`__unserialize` halves, final-stdclass, unit-enum, the static ones), `testUnicodeDirectionality`, `testFlatArrayIndent` |
| `deep_clone`: `deepclone_to_array()` (object ids in discovery order, `__wakeup()`/`__unserialize()` order, properties by scope, name and object without defaults, masks) and `deepclone_from_array()` (objects built once, shared objects shared; upstream's `ValueError` texts for malformed `classes`/`objectMeta`/`states`, `Class "X" not found.`). A class describes and builds its objects through `register_class()`; `stdClass` is built in | `symfony/polyfill-deepclone` `DeepClone.php` | the tests above read every payload back and export it again |
| `php_file`: what `include` of a data file returns (`return` of literals and arrays; other PHP refused with its line and column), and a `Parser` for files of a fixed shape around such values; moved from symfony-asset-mapper so symfony-cache's `PhpArrayAdapter` reads its files with it | none (PHP's syntax for literals) | asset-mapper's `ImportMapConfigReaderTest`, cache's `PhpArrayAdapterTest` |

## Rust shape

- Values are `php_value::Value`. PHP reads an object's state by
  reflection; here its class registers how to describe it (`State`: its
  `__serialize()` array, or its properties by scope) and how to build it
  back (`deep_clone::register_class`). An object of another class is
  refused with `Type "<class>" is not instantiable.`, a resource with
  `Type "<type> resource" is not instantiable.`.
- Not ported: PHP references (php-value has none), closures,
  `Serializable`, internal classes with their own state (dates,
  `ArrayObject`, `SplObjectStorage`, exceptions), `$foundClasses`,
  `allowed_classes`, `DeepCloner`, `Instantiator`, `Hydrator`, lazy
  objects. Reading builds an object once its values are built, so a cycle
  between objects is refused, and `__wakeup()`/`__unserialize()` run in
  that order, not in the payload's.
