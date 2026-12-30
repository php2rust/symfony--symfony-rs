<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony VarExporter

Private workspace crate: a port of the part of `symfony/var-exporter`
v8.2.2 (`c92a25ec`), as installed by symfony/demo, that
symfony/asset-mapper and symfony/cache use: `VarExporter::export()`, to
write `importmap.php` and the PHP-file cache pools, with the
`deepclone_to_array()` / `deepclone_from_array()` payload of
`symfony/polyfill-deepclone` v1.44.1 for values with objects. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_var_exporter::VarExporter;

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
| `VarExporter::export()` of a value with objects: `\deepclone_from_array(<payload>, null, true)` and whether the value is static (`export_static()`); enum cases as `\Class::Case` | `VarExporter.php`, `Internal/Exporter.php` | recorded `var-exporter-objects` (10 values: `stdClass` graphs, shared objects, a class with `__serialize()`/`__unserialize()` holding and held by objects); VarExporterTest's `testExport` fixtures for 30 cases (all but the PHP references, named closures and the PHP 8.5 one), `testUnicodeDirectionality`, `testFlatArrayIndent` |
| `deep_clone`: `deepclone_to_array()` (object ids in discovery order, `__wakeup()`/`__unserialize()` order, properties by scope, name and object without defaults, masks) and `deepclone_from_array()` (objects built once, shared objects shared; upstream's `ValueError` texts for malformed `classes`/`objectMeta`/`states`, `Class "X" not found.`). A class describes and builds its objects through `register_class()`; `stdClass` is built in | `symfony/polyfill-deepclone` `DeepClone.php` | the tests above read every payload back and export it again |
| `deep_clone::register_mutable_class()`: a class read as PHP reads it (made empty, properties written, then `__wakeup()`/`__unserialize()` in `states` order), so its objects can form cycles; `Options` (`allowed_classes`, upstream's `ValueError` texts); `instantiate()` (refuses `Closure`, `Generator`, `Reflection*`, `SplFileInfo`, `SplHeap`, throwables' interfaces...) and `hydrate()` (bare, `"\0*\0"` and `"\0Class\0"` keys; readonly rule) | `symfony/polyfill-deepclone` `DeepClone.php` | DeepCloneTest (malformed payloads, allowed classes, cycles, readonly) |
| `DeepCloner` (`deep_clone()`, `is_static_value()`, `clone()`, `clone_as()`, `to_array()`/`from_array()`, `__serialize()`), `Hydrator::hydrate()`, `Instantiator::instantiate()`, `legacy_hydrate()` (`LogicException` for code exported by var-exporter < 8.1), `Exception` (the 4 exception classes) | `DeepCloner.php`, `Hydrator.php`, `Instantiator.php`, `Internal/Hydrator.php`, `Exception/*.php` | DeepCloneTest 50 tests, HydratorTest 7, InstantiatorTest 3 (8 cases) |
| internal classes: `BcMath\Number`, `HashContext` (php-value), `DateTime`, `DateTimeImmutable`, `DateTimeZone`, `DateInterval` (with the `days` of `diff()`), `DatePeriod` (php-date), `ArrayObject`, `ArrayIterator`, `SplObjectStorage` (php-value), and the PHP throwables (`throwable::Throwable`: message, code, file, line, trace, previous) | none (PHP's own classes) | DeepCloneTest (dates, SPL objects, exceptions); VarExporterTest `testExport` `datetime`, `testHashContext`, `testBcMathNumber` |
| `\Serializable` objects (without `__serialize()`) and `__PHP_Incomplete_Class` written as their `serialize()` text in place of a class name, and read back with `unserialize()` (`deep_clone::register_serializable_class()` gives a class its `unserialize($data)`) | `symfony/polyfill-deepclone` `DeepClone.php` | VarExporterTest `testExport` (`serializable`, `foo-serializable`, `incomplete-class`) |
| `internal::Registry::unserialize()`: `unserialize()` that throws `ClassNotFoundException` for a class it cannot make; `php_file::include_exported()`: what `include` of exported code returns (code exported by var-exporter < 8.1 throws `LogicException`) | `Internal/Registry.php` | VarExporterTest `testPhpIncompleteClassesAreForbidden`, `testLoadingLegacyExportedCodeThrows` |
| `php_file`: what `include` of a data file returns (`return` of literals and arrays; other PHP refused with its line and column), and a `Parser` for files of a fixed shape around such values; moved from symfony-asset-mapper so symfony-cache's `PhpArrayAdapter` reads its files with it | none (PHP's syntax for literals) | asset-mapper's `ImportMapConfigReaderTest`, cache's `PhpArrayAdapterTest` |

## Rust shape

- Values are `php2rs_compatibility_tools::value::Value`. PHP reads an object's state by
  reflection; here its class registers how to describe it (`State`: its
  `__serialize()` array, or its properties by scope) and how to build it
  back (`deep_clone::register_class`). An object of another class is
  refused with `Type "<class>" is not instantiable.`, a resource with
  `Type "<type> resource" is not instantiable.`.
- Not ported: PHP references (php-value has none), closures (a php-value
  closure has no function name), `$foundClasses`, lazy objects,
  `HashContext` of another algorithm than md5. A class registered with `register_class()` is built in one
  step from its values, so its objects cannot be part of a cycle; a class
  registered with `register_mutable_class()` (and `stdClass`) can.
