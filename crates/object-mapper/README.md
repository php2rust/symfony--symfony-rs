# Symfony ObjectMapper

Private workspace crate: a port of `symfony/object-mapper` v8.1.15
(`c45400c2`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

The mapper maps PHP objects (`php_value::Object`) as upstream does with
reflection and `#[Map]` attributes. Rust has no PHP classes, so the
crate has a small class runtime (`symfony_object_mapper::php`): a class
is declared with its reflection data (`ClassInfo`), its attributes and
its method bodies (plain statements or Rust functions). Its objects
support what the mapper needs of PHP: typed and uninitialized
properties, `__get()`/`__isset()`, constructor promotion, `clone`, and
lazy ghosts and proxies (`ReflectionClass::newLazyGhost()`,
`newLazyProxy()`).

```rust
use symfony_object_mapper::{ObjectMapper, Target};

let mapper = ObjectMapper::new();
let source = php_value::value::new_object(php_value::object::StdClass::default());
// stdClass has no #[Map] attribute and no target was given.
assert!(mapper.map(&source, Target::None).is_err());
```

| Contract | Source | Evidence |
|---|---|---|
| `ObjectMapper::map()`: targets from `#[Map]` on the source or the target, class names or objects, constructor arguments, variadic and promoted parameters, lazy ghosts for nested objects, Doctrine and virtual proxies as sources, nested merges, the recursion cache, conditions and transforms (callables, services from the locators, `ObjectMapperAwareInterface`), the property accessor (feature `property-access`, default), `withObjectMapper()` | `ObjectMapper.php`, `ClassHierarchyTrait.php`, `ObjectMapperInterface.php`, `ObjectMapperAwareInterface.php` | ObjectMapperTest |
| `#[Map]` and `Mapping` | `Attribute/Map.php`, `Metadata/Mapping.php` | ObjectMapperTest |
| `ReflectionObjectMapperMetadataFactory`, `ReverseClassObjectMapperMetadataFactory` (class maps) | `Metadata/*.php` | ObjectMapperTest |
| `ClassRule`, `ClassRuleList`, `IsNotNull`, `SourceClass`, `TargetClass` | `Condition/*.php` | ObjectMapperTest |
| `MapCollection` | `Transform/MapCollection.php` | ObjectMapperTest |
| The exceptions as one error with a class | `Exception/*.php` | ObjectMapperTest |
| `ReverseMappingPass` and the run-time constructors of FrameworkBundle's `object_mapper.php` services: `ObjectMapper`, the metadata factories, `MapCollection` (feature `dependency-injection`) | `DependencyInjection/ReverseMappingPass.php` | ReverseMappingPassTest, FrameworkBundle's ObjectMapperTest |

The test fixtures (`Tests/Fixtures`) are declared from a recording of
PHP's reflection (`scripts/record.sh object-mapper-fixtures`, into
`tests/data/fixtures.json`); their method bodies that are more than
plain statements are Rust in `tests/bodies.rs`.

All 208 upstream tests are ported.

- PHP 8.4 records the fixtures. It cannot read closures in attributes, so
  the two `ClosureCallable` classes are declared by hand in the test.
- As in PHP, an object of `stdClass`, of a class without instance
  properties or of a class that extends an internal class cannot be a lazy
  ghost: it is mapped at once.
- The map of the objects that are already mapped holds weak references to
  the targets, so that two lazy ghosts that refer to each other do not
  leak.
