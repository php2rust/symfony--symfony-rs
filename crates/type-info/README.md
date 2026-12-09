# Symfony TypeInfo

Private workspace crate: a port of `symfony/type-info` v8.1.10
(`2083d451`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

This part holds the type model, its factory, `TypeContext`, its
factory (namespace and `use` statements; not yet `@template` and type
aliases) and the reflection type resolvers. The PHPDoc string resolver
needs a port of `phpstan/phpdoc-parser`, so it is not here yet; its tests
and the tests that use it (44) are pending.

```rust
use symfony_type_info::{Type, TypeIdentifier};

let ty = Type::nullable(Type::list(Some(Type::int()))?)?;
assert_eq!(ty.to_string(), "list<int>|null");
assert!(ty.is_identified_by(&[TypeIdentifier::Array.into()]));
# Ok::<(), symfony_type_info::Exception>(())
```

| Contract | Source | Evidence |
|---|---|---|
| `TypeIdentifier`: the cases, `values()`, `from()` with PHP's `ValueError` text, `isStandalone()`, `isScalar()`, `isBool()` | `TypeIdentifier.php` | TypeFactoryTest, every type test |
| The types: builtin, object, enum, backed enum, object shape, generic, collection (lists), array shape (sealed or with extra keys), template, union, nullable, intersection. Their constructors' checks and messages, `__toString()`, `isIdentifiedBy()` (class names through `is_a()`), `isNullable()`, `accepts()` and `traverse()` | `Type.php`, `Type/*.php` | ArrayShapeTypeTest, BackedEnumTypeTest, BuiltinTypeTest, CollectionTypeTest, EnumTypeTest, GenericTypeTest, IntersectionTypeTest, NullableTypeTest, ObjectShapeTypeTest, ObjectTypeTest, TemplateTypeTest, UnionTypeTest, TypeTest (81) |
| The factory: every helper of `TypeFactoryTrait`, unions flattened and made nullable, `mergeCollectionValueTypes()`, `fromValue()` for scalars, callables, resources, objects, enums, arrays, `Traversable` and `ArrayAccess` objects | `TypeFactoryTrait.php`, `Type/CollectionType.php` | TypeFactoryTest (17, 21 `fromValue()` rows) |
| `TypeContext`: `normalize()`, declaring, called and parent class; `TypeContextFactory::createFromClassName()` and `createFromReflection()` with the namespace and the `use` statements of the class file and of its traits (LF and CRLF), cached per class | `TypeContext/*.php` | TypeContextTest (6), TypeContextFactoryTest (5) |
| The reflection resolvers: reflection types, property, parameter and return types (PHP's tentative return types too), `self`, `static` and `parent` through the context, and `TypeResolver` that picks a resolver per subject | `TypeResolver/Reflection*.php`, `TypeResolver/TypeResolver*.php` | ReflectionTypeResolverTest (5), ReflectionPropertyTypeResolverTest (6), ReflectionParameterTypeResolverTest (8), ReflectionReturnTypeResolverTest (8), TypeResolverTest (2) |
| The exceptions: `InvalidArgumentException`, `LogicException`, `RuntimeException`, `UnsupportedException` (subject and previous exception) | `Exception/*.php` | the tests above check classes and messages |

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
  next to the declaration (`ClassSource`), and `TypeContextFactory`
  reads the class file from that file name as PHP does.
- A resolver subject (`mixed $subject` in PHP) is
  `reflection::Subject`: a string, a reflection type, class, property,
  parameter, function or method, or any other value.
- `accepts()` and `fromValue()` iterate `Traversable` values; what the
  iteration throws is returned as an error (PHP throws it too).
- A constructor called with a type of the wrong class gives PHP's
  `TypeError` text without its "called in" part.
