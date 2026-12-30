<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony PropertyInfo (partial)

Private workspace crate: a partial port of `symfony/property-info` v8.2.2
(`6d9c3430`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

This crate holds the extractor interfaces, `ReflectionExtractor`,
`PropertyInfoExtractor`, its PSR-6 cache, `ConstructorExtractor`,
`PhpStanExtractor`, `PhpDocExtractor` with `PhpDocTypeHelper`, and the
DependencyInjection passes (feature `dependency-injection`). Of the 220
upstream tests, 202 are ported; 16 wait for `PropertyInfoBundle` and
`PropertyInfoCacheWarmer`, and upstream skips the other 2 with a
symfony/type-info before 8.2. `SerializerExtractor` is in symfony-serializer
(`symfony_serializer::property_info`), which depends on this crate.

| Contract | Source | Evidence |
|---|---|---|
| PropertyReadInfo and PropertyWriteInfo (types, names, visibility, static, by-reference, adder and remover pairs, constructor, errors) | `PropertyReadInfo.php`, `PropertyWriteInfo.php` | ReflectionExtractorTest; PropertyAccessorTest through symfony-property-access |
| The extractor interfaces: read info, write info, property list, type, access, initializable, description, constructor argument type | `Property*ExtractorInterface.php`, `Extractor/ConstructorArgumentTypeExtractorInterface.php` | ReflectionExtractorTest |
| PropertyInfoExtractor: each question to its extractors in order, the first answer wins | `PropertyInfoExtractor.php`, `PropertyInfoExtractorInterface.php` | AbstractPropertyInfoExtractorTest (9) |
| PropertyInfoCacheExtractor: answers kept in a PSR-6 pool under `rawurlencode($method.'.'.serialize($arguments))`, and in memory | `PropertyInfoCacheExtractor.php` | PropertyInfoCacheExtractorTest (9) |
| `#[WithAccessors]`: the getter, setter, adder and remover of a property, read from `ClassSource::property_attributes`; the exceptions | `Attribute/WithAccessors.php`, `Exception/*.php` | WithAccessorsTest (2), ReflectionExtractorTest |
| Types inherited from the doc blocks of the overridden methods, properties and constructor parameters | `Util/PhpDocInheritance.php` | PhpDocExtractorTest, PhpStanExtractorTest |
| ConstructorExtractor | `Extractor/ConstructorExtractor.php` | ConstructorExtractorTest (3) |
| PropertyInfoPass, PropertyInfoConstructorPass: the tagged extractors by priority, as iterator arguments; `dependency_injection::register_classes()` gives a container's class registry their constructors (`FrameworkBundle` creates them by class name), and those of `ReflectionExtractor` (`ReflectionExtractorObject`: the prefixes, access and magic flags; an inflector is refused), `PhpStanExtractor` and `PhpDocExtractor` (`dependency_injection::doc_block_extractor_object`: the services FrameworkBundle registers without arguments, read as type, description and constructor argument type extractors), `PropertyInfoExtractor` and `ConstructorExtractor` (`dependency_injection::extractor_objects`: the iterables of extractor services are read at the first question; an extractor the port does not know leaves the questions unanswered, and `getType()` throws a `LogicException`), and `construct_property_info_cache_extractor()` for `property_info.cache` (a `PropertyInfoCacheExtractor` over the `property_info` service and a pool the caller finds; FrameworkBundle registers it with symfony/cache's pools) ; an extractor service of another package is an `ExtractorService` (`instanceof` its class, its `parents` and the extractor interfaces it implements) | `DependencyInjection/*.php` | PropertyInfoPassTest (2), PropertyInfoConstructorPassTest (2), RemovePropertyInfoCachePassTest (2); `tests/doc_block_extractor_object_test.rs`, `tests/extractor_service_test.rs` (1) |
| ReflectionExtractor: `getReadInfo()` and `getWriteInfo()` (accessor, mutator, adder and remover prefixes, magic methods, constructor, hooks, asymmetric visibility, error messages), `getProperties()`, `getType()` (mutator, accessor, constructor, `set` hook, declared type, default value), `getTypeFromConstructor()`, `isReadable()`, `isWritable()`, `isInitializable()`, `getPropertyName()` (the property an accessor or mutator belongs to) | `Extractor/ReflectionExtractor.php` | ReflectionExtractorTest (85) |
| PhpStanExtractor: `getType()` from the property's `@var`, the constructor's `@param` of a promoted property, the accessor's `@return` or the mutator's `@param` (prefixes, a list for adders and removers, static, `void`/`never` and visibility rules, traits), `getTypeFromConstructor()`, `getShortDescription()` and `getLongDescription()` (template markers, `@var` and `@param` descriptions) | `Extractor/PhpStanExtractor.php` | PhpStanExtractorTest (44 of 46) |
| PhpDocExtractor (on phpdocumentor/reflection-docblock and type-resolver, the php2rust port): `getType()`, `getTypeFromConstructor()`, `getShortDescription()`, `getLongDescription()` and `getDocBlock()` from the property, the promoted constructor `@param`, accessors and mutators (prefixes, traits, `self`/`static`/`parent`, nullable generics); `PropertyDocBlockExtractorInterface` | `Extractor/PhpDocExtractor.php`, `Util/PhpDocTypeHelper.php`, `PropertyDocBlockExtractorInterface.php` | PhpDocExtractorTest (37), ClassKeywordsResolutionTest (1), PhpStanExtractorTest::testDummyNamespaceWithProperty |
| `PropertyInfoBundle`, `PropertyInfoCacheWarmer` and `Resources/config/property_info.php` (feature `dependency-injection`): the warmer writes the types to a PHP cache file, with `symfony_cache::cache_warmer` | `PropertyInfoBundle.php`, `CacheWarmer/PropertyInfoCacheWarmer.php` | PropertyInfoBundleTest, PropertyInfoBundleExtensionTest, PropertyInfoCacheWarmerTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

How the Rust form differs from PHP's:

- `getReadInfo()` and `getWriteInfo()` take the class as a
  `php2rs_compatibility_tools::value::reflection::ClassInfo`, as symfony-property-access has it
  from the object. The other methods take a class name, as PHP does, and
  find the class in `symfony_type_info::class_table` (PHP's loaded
  classes). An undeclared class is one PHP cannot load.
- `$context` is the `Context` struct of the keys the extractors read.
- `getType()` and `getTypeFromConstructor()` return a `Result`: what the
  type resolution throws, other than `UnsupportedException`, is an error
  (PHP throws it).
- `getProperties()`, `isReadable()`, `isWritable()`, `getReadInfo()`,
  `getWriteInfo()` and `getPropertyName()` return a `Result`: a wrong
  `#[WithAccessors]` is an error, as PHP throws a `MappingException`.
- Upstream keeps the read infos of all `ReflectionExtractor` objects in
  one static cache; this port computes them for each question.
- `ReflectionExtractor::isReadable()` returns `bool`; PHP's `?bool` is never `null` there.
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

- `PhpDocTypeHelper` has no branches for phpDocumentor's `Collection`
  and `LegacyScalar` types: type-resolver 2 does not have them.
  `PhpDocExtractor::new()` with no factory and no
  `phpdocumentor/reflection-docblock` cannot happen (the crate is a
  dependency), so the upstream `LogicException` has no Rust case.
