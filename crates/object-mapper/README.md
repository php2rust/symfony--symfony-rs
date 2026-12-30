<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony ObjectMapper

Private workspace crate: a port of `symfony/object-mapper` v8.2.2
(`6c6a49c3`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

The mapper maps PHP objects (`php2rs_compatibility_tools::value::Object`) as upstream does with
reflection and `#[Map]` attributes. Rust has no PHP classes, so the
crate has a small class runtime (`php2rs_rustfony_object_mapper::php`): a class
is declared with its reflection data (`ClassInfo`), its attributes and
its method bodies (plain statements or Rust functions). Its objects
support what the mapper needs of PHP: typed and uninitialized
properties, `__get()`/`__isset()`, constructor promotion, `clone`, and
lazy ghosts and proxies (`ReflectionClass::newLazyGhost()`,
`newLazyProxy()`).

```rust
use php2rs_rustfony_object_mapper::{ObjectMapper, Target};

let mapper = ObjectMapper::new();
let source = php2rs_compatibility_tools::value::value::new_object(php2rs_compatibility_tools::value::object::StdClass::default());
// stdClass has no #[Map] attribute and no target was given.
assert!(mapper.map(&source, Target::None).is_err());
```

| Contract | Source | Evidence |
|---|---|---|
| `ObjectMapper::map()`: targets from `#[Map]` on the source or the target, class names or objects, constructor arguments, variadic and promoted parameters, lazy ghosts for nested objects, Doctrine and virtual proxies as sources, nested merges, the recursion cache, conditions and transforms (callables, services from the locators, `ObjectMapperAwareInterface`), the property accessor (feature `property-access`, default), `withObjectMapper()` | `ObjectMapper.php`, `ClassHierarchyTrait.php`, `ObjectMapperInterface.php`, `ObjectMapperAwareInterface.php` | ObjectMapperTest |
| `#[Map]` and `Mapping` | `Attribute/Map.php`, `Metadata/Mapping.php` | ObjectMapperTest |
| `ReflectionObjectMapperMetadataFactory`, `ReverseClassObjectMapperMetadataFactory` (class maps), `EnumMappingMetadataFactory` with `MapEnum` (enums to and from their values), `PropertyTypeMappingMetadataFactory` (nested objects by the type of the property) | `Metadata/*.php`, `Transform/MapEnum.php` | ObjectMapperTest, ObjectMapperWithEnumTest, EnumMappingMetadataFactoryTest |
| The class metadata, property metadata and property name factories: by reflection, in a PSR-6 pool, and shared by key | `Metadata/Reflection*.php`, `Metadata/Cache*.php`, `Metadata/Shared*.php`, `Metadata/PropertyReadability.php` | the tests in `Tests/Metadata`, ObjectMapperWithPropertyAccessorTest |
| `ClassRule`, `ClassRuleList`, `IsNotNull`, `SourceClass`, `TargetClass` | `Condition/*.php` | ObjectMapperTest |
| `MapCollection`, `MappingAwareTransformCallableInterface` | `Transform/MapCollection.php`, `MappingAwareTransformCallableInterface.php` | ObjectMapperTest |
| The exceptions as one error with a class | `Exception/*.php` | ObjectMapperTest |
| `ReverseMappingPass` and the run-time constructors of FrameworkBundle's `object_mapper.php` services: `ObjectMapper`, the metadata factories, `MapCollection` (feature `dependency-injection`) | `DependencyInjection/ReverseMappingPass.php` | ReverseMappingPassTest, FrameworkBundle's ObjectMapperTest |
| `ObjectMapperBundle`, `ObjectMapperCacheWarmer` and `Resources/config/object_mapper.php` (feature `dependency-injection`), with the container constructors of the metadata factories | `ObjectMapperBundle.php`, `CacheWarmer/ObjectMapperCacheWarmer.php` | ObjectMapperBundleTest, ObjectMapperCacheWarmerTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

The test fixtures (`Tests/Fixtures`) are declared from a recording of
PHP's reflection (`scripts/record.sh object-mapper-fixtures`, into
`tests/data/fixtures.json`); their method bodies that are more than
plain statements are Rust in `tests/bodies.rs`.

All 321 upstream tests are ported.

- PHP 8.4 records the fixtures. It cannot read closures in attributes, so
  the two `ClosureCallable` classes are declared by hand in the test.
- As in PHP, an object of `stdClass`, of a class without instance
  properties or of a class that extends an internal class cannot be a lazy
  ghost: it is mapped at once.
- The map of the objects that are already mapped holds weak references to
  the targets, so that two lazy ghosts that refer to each other do not
  leak.
- The advice to install the property-access component depends on the build
  feature `property-access`, not on an installed class.
