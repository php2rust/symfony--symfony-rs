# Symfony PropertyInfo (partial)

Private workspace crate: a partial port of `symfony/property-info` v8.1.10
(`cb5bfc9f`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

This crate holds the extractor interfaces, `ReflectionExtractor`,
`PropertyInfoExtractor`, its PSR-6 cache, `ConstructorExtractor`,
`PhpStanExtractor`, and the DependencyInjection passes (feature
`dependency-injection`). 110 of the 143 upstream tests are ported; the
PhpDoc and Serializer extractors are pending.

| Contract | Source | Evidence |
|---|---|---|
| PropertyReadInfo and PropertyWriteInfo (types, names, visibility, static, by-reference, adder and remover pairs, constructor, errors) | `PropertyReadInfo.php`, `PropertyWriteInfo.php` | ReflectionExtractorTest; PropertyAccessorTest through symfony-property-access |
| The extractor interfaces: read info, write info, property list, type, access, initializable, description, constructor argument type | `Property*ExtractorInterface.php`, `Extractor/ConstructorArgumentTypeExtractorInterface.php` | ReflectionExtractorTest |
| PropertyInfoExtractor: each question to its extractors in order, the first answer wins | `PropertyInfoExtractor.php`, `PropertyInfoExtractorInterface.php` | AbstractPropertyInfoExtractorTest (8) |
| PropertyInfoCacheExtractor: answers kept in a PSR-6 pool under `rawurlencode($method.'.'.serialize($arguments))`, and in memory | `PropertyInfoCacheExtractor.php` | PropertyInfoCacheExtractorTest (8) |
| ConstructorExtractor | `Extractor/ConstructorExtractor.php` | ConstructorExtractorTest (3) |
| PropertyInfoPass, PropertyInfoConstructorPass: the tagged extractors by priority, as iterator arguments | `DependencyInjection/*.php` | PropertyInfoPassTest (2), PropertyInfoConstructorPassTest (2) |
| ReflectionExtractor: `getReadInfo()` and `getWriteInfo()` (accessor, mutator, adder and remover prefixes, magic methods, constructor, hooks, asymmetric visibility, error messages), `getProperties()`, `getType()` (mutator, accessor, constructor, `set` hook, declared type, default value), `getTypeFromConstructor()`, `isReadable()`, `isWritable()`, `isInitializable()` | `Extractor/ReflectionExtractor.php` | ReflectionExtractorTest (57) |
| PhpStanExtractor: `getType()` from the property's `@var`, the constructor's `@param` of a promoted property, the accessor's `@return` or the mutator's `@param` (prefixes, a list for adders and removers, static, `void`/`never` and visibility rules, traits), `getTypeFromConstructor()`, `getShortDescription()` and `getLongDescription()` (template markers, `@var` and `@param` descriptions) | `Extractor/PhpStanExtractor.php` | PhpStanExtractorTest (30; `testDummyNamespaceWithProperty` waits for PhpDocExtractor) |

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
- The cache stores PHP values; a type is stored as a `TypeValue` object
  of the type's PHP class. A pool that fails to read an item makes the
  call skip the cache (PHP would throw; keys that `rawurlencode()` makes
  are always valid PSR-6 keys, so only a broken pool fails).
- The test fixtures are declared from how PHP reflects them, recorded by
  `oracle/recorders/property_info_fixtures.php` (`scripts/record.sh
  property-info-fixtures`) into `tests/data/fixtures.json`.

- `PhpStanExtractor::new()` takes `AccessFilter` for upstream's
  `$allowPrivateAccess`. The descriptions treat a doc comment that the
  parser rejects as no doc comment (PHP would throw).

Not ported yet: the PhpDoc extractor, `PhpDocTypeHelper` and
`PropertyDocBlockExtractorInterface` (they need phpdocumentor's
reflection-docblock), and SerializerExtractor (needs symfony/serializer's
class metadata and attribute loader).
