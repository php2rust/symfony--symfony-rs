<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony PropertyAccess

Private workspace crate: a port of `symfony/property-access` v8.2.3
(`a4e6d180`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

PHP objects are `php_value` objects. A class is described by a
`php2rs_compatibility_tools::value::reflection::ClassInfo` (methods, parameters, properties,
visibility, hooks, magic methods). Objects without a `ClassInfo` get one
made from their class name and methods.

| Contract | Source | Evidence |
|---|---|---|
| Objects that keep their properties themselves (doctrine-bridge's ORM entities): their class description is the one declared in type-info's class table, and a crate registers how their public properties are written (`property_accessor::register_property_writer`) | none | doctrine-bridge `entity_property_writer_test.rs`; the UX live-component form tests (symfony--ux-rs) |
| PropertyPath: parsing (`.` properties, `[...]` indexes, `?` null-safe parts), `getLength()`, `getParent()`, `getElements()`, `getElement()`, `isProperty()`, `isIndex()`, `isNullSafe()`, `__toString()`, the iterator; a PHP object value (`PropertyPath::object()`), so option arrays can hold one; InvalidPropertyPathException, OutOfBoundsException with the upstream messages | `PropertyPath.php`, `PropertyPathInterface.php`, `PropertyPathIterator.php`, `PropertyPathIteratorInterface.php`, `Exception/*` | PropertyPathTest (28 of 28) |
| A `PropertyPath` as PHP code uses it: its methods by name and `foreach` (not `getIterator()`) | `PropertyPath.php` | `tests/property_path_object.rs` (51 calls recorded from PHP) |
| PropertyPathBuilder: `append()`, `appendIndex()`, `appendProperty()`, `remove()`, `replace()` with offsets and lengths, `replaceByIndex()`, `replaceByProperty()`, `getLength()`, `getPropertyPath()`, `__toString()` | `PropertyPathBuilder.php` | PropertyPathBuilderTest (29 of 29) |
| PropertyAccessor: `getValue()`, `setValue()`, `isReadable()`, `isWritable()` on arrays, objects, ArrayAccess, ArrayObject and Traversable objects; getters (`get`, `is`, `has`, `can`), setters, adders and removers (singular forms through the inflector), constructor promotion, public and hooked properties, asymmetric visibility, magic `__get`, `__set`, `__isset`, `__call` (each one on or off), uninitialized typed properties, null-safe paths, `stdClass` dotted names, readonly properties; NoSuchPropertyException, NoSuchIndexException, UnexpectedTypeException, InvalidArgumentException, AccessException, UninitializedPropertyException with the upstream messages; TypeErrors from the accessor's own calls turned into InvalidArgumentException; values written back through references to arrays | `PropertyAccessor.php`, `PropertyAccessorInterface.php` | PropertyAccessorTest (126 of 136), PropertyAccessorArrayTest, PropertyAccessorArrayObjectTest, PropertyAccessorTraversableArrayObjectTest (14 of 14 each), PropertyAccessorNonTraversableArrayObjectTest (6 of 6) |
| Read and write info cache: the info arrays stored in a PSR-6 pool (`CachePool`), skipped for a `NullAdapter`; `createCache()` | `PropertyAccessor.php` | the tests above, with and without a pool |
| PropertyAccessorBuilder and PropertyAccess factory: every enable, disable and is method, the cache pool, the read and write info extractors | `PropertyAccessorBuilder.php`, `PropertyAccess.php` | PropertyAccessorBuilderTest (13 of 13) |
| Feature `dependency-injection`: `register_classes()` gives a container the `PropertyAccessor` constructor (`PropertyAccessorObject`: the magic and exception flags, an `ArrayAdapter` or `PhpFilesAdapter` cache pool, `ReflectionExtractor` read and write info extractors; a `NullAdapter` taken as no pool; other pools and extractors refused with a `LogicException`; `getValue()`, `setValue()` of an object, `isReadable()` and `isWritable()` by their names, where `setValue()` of an array is refused, because a call by name has no reference), and the static `createCache()` (`cache.property_access` when not in debug) giving symfony-cache's `NullAdapterObject`; `PropertyAccessorInterface` for `Arc<T>` | `PropertyAccessor.php` (constructor, `createCache()`), FrameworkBundle `Resources/config/property_access.php` | `tests/service_objects.rs` (11) |
| `PropertyAccessBundle`, `RemovePropertyAccessCachePass` and `Resources/config/property_access.php` (feature `dependency-injection`) | `PropertyAccessBundle.php` | PropertyAccessBundleTest, PropertyAccessBundleExtensionTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

Not applicable (10 tests):

- SimpleXMLElement is not ported: testSetSimpleXmlElementChild,
  testSetChildOfSimpleXmlElementSubclass, testSetSimpleXmlElementAttribute,
  testSimpleXmlElementChildrenWithSameNameAreNotWritable.
- PDO is not ported: testPdoRowColumnIsNotWritable.
- PHP 8.4 lazy objects: php-value does not run lazy initializers.
  testGetValuePropertyThrowsExceptionIfUninitializedWithLazyGhost,
  testGetValueGetterThrowsExceptionIfUninitializedWithLazyGhost,
  testIsReadableWithMissingPropertyAndLazyGhost,
  testIsWritableDoesNotInitializeLazyGhost,
  testSetValueOfMissingPropertyDoesNotInitializeLazyGhost.

Differences:

- `createCache()` always gives a `NullAdapter`. Upstream uses APCu when it
  is enabled; APCu does not exist outside PHP.
- The `IS_REF_CHAINED` flag is not kept. `setValue()` stops at the first
  value written through a reference or at the first object, which gives the
  same result.

The PHP test fixtures (`Tests/Fixtures/*.php`) are Rust classes in
`tests/fixtures.rs`.
