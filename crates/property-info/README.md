# Symfony PropertyInfo (partial)

Private workspace crate: a partial port of `symfony/property-info` v8.1.10
(`cb5bfc9f`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

This crate holds the extractor interfaces and the `ReflectionExtractor`.
57 of the 143 upstream tests are ported; the other extractors and the
DependencyInjection passes are pending.

| Contract | Source | Evidence |
|---|---|---|
| PropertyReadInfo and PropertyWriteInfo (types, names, visibility, static, by-reference, adder and remover pairs, constructor, errors) | `PropertyReadInfo.php`, `PropertyWriteInfo.php` | ReflectionExtractorTest; PropertyAccessorTest through symfony-property-access |
| The extractor interfaces: read info, write info, property list, type, access, initializable, description, constructor argument type | `Property*ExtractorInterface.php`, `Extractor/ConstructorArgumentTypeExtractorInterface.php` | ReflectionExtractorTest |
| ReflectionExtractor: `getReadInfo()` and `getWriteInfo()` (accessor, mutator, adder and remover prefixes, magic methods, constructor, hooks, asymmetric visibility, error messages), `getProperties()`, `getType()` (mutator, accessor, constructor, `set` hook, declared type, default value), `getTypeFromConstructor()`, `isReadable()`, `isWritable()`, `isInitializable()` | `Extractor/ReflectionExtractor.php` | ReflectionExtractorTest (57) |

How the Rust form differs from PHP's:

- `getReadInfo()` and `getWriteInfo()` take the class as a
  `php_value::reflection::ClassInfo`, as symfony-property-access has it
  from the object. The other methods take a class name, as PHP does, and
  find the class in `symfony_type_info::class_table` (PHP's loaded
  classes). An undeclared class is one PHP cannot load.
- `$context` is the `Context` struct of the keys the extractors read.
- `getType()` and `getTypeFromConstructor()` return a `Result`: what the
  type resolution throws, other than `UnsupportedException`, is an error
  (PHP throws it).
- `isReadable()` returns `bool`; PHP's `?bool` is never `null` there.
- The test fixtures are declared from how PHP reflects them, recorded by
  `oracle/recorders/property_info_fixtures.php` (`scripts/record.sh
  property-info-fixtures`) into `tests/data/fixtures.json`.

Not ported yet: PropertyInfoExtractor, PropertyInfoCacheExtractor, the
PhpDoc and PhpStan extractors (they need a port of
phpstan/phpdoc-parser), SerializerExtractor (needs symfony/serializer's
class metadata), ConstructorExtractor, and the DependencyInjection passes.
