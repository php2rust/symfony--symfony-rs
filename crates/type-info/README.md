<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony TypeInfo

Private workspace crate: a port of `symfony/type-info` v8.2.3
(`3452f44f`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

This crate holds the type model, its factory, `TypeContext` and its
factory (namespace, `use` statements, `@template` and type aliases), the
reflection type resolvers and the PHPDoc resolvers. PHPDoc strings are
parsed with `phpstan-phpdoc-parser`, php2rust's port of
phpstan/phpdoc-parser.

```rust
use php2rs_rustfony_type_info::{Type, TypeIdentifier};

let ty = Type::nullable(Type::list(Some(Type::int()))?)?;
assert_eq!(ty.to_string(), "list<int>|null");
assert!(ty.is_identified_by(&[TypeIdentifier::Array.into()]));
# Ok::<(), php2rs_rustfony_type_info::Exception>(())
```

| Contract | Source | Evidence |
|---|---|---|
| `TypeIdentifier`: the cases, `values()`, `from()` with PHP's `ValueError` text, `isStandalone()`, `isScalar()`, `isBool()` | `TypeIdentifier.php` | TypeFactoryTest, every type test |
| The types: builtin, object, enum, backed enum, object shape, generic, collection (lists), array shape (sealed or with extra keys), template, union, nullable, intersection. Their constructors' checks and messages, `__toString()`, `isIdentifiedBy()` (class names through `is_a()`), `isNullable()`, `accepts()`, `traverse()`, `map()` (bottom-up, unions reduced) and `getMismatches()` (`TypeMismatch`: path, expected and actual type) | `Type.php`, `Type/*.php`, `TypeMismatch.php` | ArrayShapeTypeTest, BackedEnumTypeTest, BuiltinTypeTest, CollectionTypeTest, EnumTypeTest, GenericTypeTest, IntersectionTypeTest, NullableTypeTest, ObjectShapeTypeTest, ObjectTypeTest, TemplateTypeTest, UnionTypeTest, TypeTest (95 of 96, 1 n/a: the enum is closed) |
| The factory: every helper of `TypeFactoryTrait`, unions flattened and made nullable, `mergeCollectionValueTypes()`, `fromValue()` for scalars, callables, resources, objects, enums, arrays, `Traversable` and `ArrayAccess` objects | `TypeFactoryTrait.php`, `Type/CollectionType.php` | TypeFactoryTest (22 of 23, 21 `fromValue()` rows) |
| `TypeContext`: `normalize()`, declaring, called and parent class; `TypeContextFactory::createFromClassName()` and `createFromReflection()` with the namespace and the `use` statements of the class file and of its traits (LF and CRLF), cached per class; `@template` with its variance and prefixes (also of the parent class and of functions), the types that `@extends`, `@implements` and `@use` tags give to the templates of a parent class, interface or trait, `@phpstan-type`/`@psalm-type` aliases, imported aliases and extra aliases, with upstream's errors for unknown, recursive and cyclic aliases | `TypeContext/*.php` | TypeContextTest (6), TypeContextFactoryTest (27) |
| `StringTypeResolver`: PHPDoc type strings (and `Stringable` values) to types: keywords, classes through the context, `self`/`static`/`parent`, generics, `array`/`list`/`iterable` forms, shapes, `key-of`/`value-of`, constants and wildcards (class constants from the class table), templates, aliases and extra aliases; upstream's messages and the wrapped `DomainException` of an unsupported string | `TypeResolver/StringTypeResolver.php` | StringTypeResolverTest (33 of 34, 1 n/a: there is no autoloader) |
| `PhpDocAwareReflectionTypeResolver`: `@var`, `@param` (also for promoted properties) and `@return` read from the doc comments in the class table, else from those of the parent class, the interfaces and the abstract trait methods that the member overrides (with the same native type), with a fall back to the reflection type | `TypeResolver/PhpDocAwareReflectionTypeResolver.php` | PhpDocAwareReflectionTypeResolverTest (3), TypeResolverTest (`testResolve`) |
| The reflection resolvers: reflection types, property, parameter and return types (PHP's tentative return types too), `self`, `static` and `parent` through the context, and `TypeResolver` that picks a resolver per subject | `TypeResolver/Reflection*.php`, `TypeResolver/TypeResolver*.php` | ReflectionTypeResolverTest (5), ReflectionPropertyTypeResolverTest (6), ReflectionParameterTypeResolverTest (8), ReflectionReturnTypeResolverTest (8), TypeResolverTest (2) |
| The exceptions: `InvalidArgumentException`, `LogicException`, `RuntimeException`, `UnsupportedException` (subject and previous exception) | `Exception/*.php` | the tests above check classes and messages |
| `TypeInfoBundle` and its `Resources/config/type_info.php` (feature `dependency-injection`), with the container constructors of the resolvers | `TypeInfoBundle.php` | TypeInfoBundleTest, TypeInfoBundleExtensionTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |
| The factory methods of `Type`, the methods of each type class and the cases of `TypeIdentifier`, called by name (`TypeValue`) | `Type.php`, `TypeFactoryTrait.php`, `Type/*.php`, `TypeIdentifier.php` | recorded calls (`scripts/record.sh type-info-by-name`) |

How the Rust form differs from PHP's:

- PHP's class tree of types is the `Type` enum, one variant per final
  class. `instanceof ObjectType` is `Type::is_object_type()` (enum types
  are object types), `instanceof CollectionType` is
  `Type::as_collection()` (array shapes are collections),
  `instanceof UnionType` is `Type::as_union()` (nullable types are
  unions), and the wrapping and composite interfaces are
  `Type::get_wrapped_type()` and `Type::is_composite()`.
- `true()`, `false()` and `enum()` are `true_type()`, `false_type()` and
  `enum_of()` (Rust keywords); `object($class)` is `object_of($class)`.
  `traverse($traverseComposite, $traverseWrapped)` takes a `Traversal`.
- PHP knows a class once it is loaded. Here the classes, interfaces and
  enums that types name are declared in `class_table` (a converter
  generates the declarations); an undeclared class is one PHP cannot
  load, so `is_a()` on it is false. PHP's own classes that the component
  meets (`Traversable`, `ArrayObject`, `DateTime`, ...) are declared from
  the start. `is_callable('name')` knows a short list of PHP functions
  and the functions declared with `class_table::declare_function()`.
- php-value's `ClassInfo` has no file name, namespace, `use` statements
  or doc comments. `class_table::declare_with_source()` stores them
  next to the declaration (`ClassSource`, with the abstract methods and
  the doc comments of the `use` statements for traits), and `TypeContextFactory`
  reads the class file from that file name as PHP does.
- A resolver subject (`mixed $subject` in PHP) is
  `reflection::Subject`: a string, a reflection type, class, property,
  parameter, function or method, or any other value.
- `accepts()` and `fromValue()` iterate `Traversable` values; what the
  iteration throws is returned as an error (PHP throws it too).
- A constructor called with a type of the wrong class gives PHP's
  `TypeError` text without its "called in" part.
