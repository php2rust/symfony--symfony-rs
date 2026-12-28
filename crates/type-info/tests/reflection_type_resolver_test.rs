//! Port of ReflectionTypeResolverTest.php.
//!
//! The oracle is PHP 8.4: `self` and `parent` need a type context
//! (PHP 8.5 resolves them in reflection).
//!
//! Upstream: symfony/type-info Tests/TypeResolver/ReflectionTypeResolverTest.php

use php2rs_rustfony_type_info::reflection::Subject;
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;
use php2rs_rustfony_type_info::type_resolver::{ReflectionTypeResolver, TypeResolverInterface};
use php2rs_rustfony_type_info::{IsList, Type};

use crate::common::{
    ABSTRACT_DUMMY, DUMMY, DUMMY_BACKED_ENUM, DUMMY_BACKED_ENUM_INTERFACE, DUMMY_ENUM,
    REFLECTION_EXTRACTABLE_DUMMY, TestResult, class,
};

const INVALID_ARGUMENT: &str = "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException";

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the upstream data provider, case by case"
)]
fn testResolve() -> TestResult {
    let resolver = ReflectionTypeResolver;
    let reflection = class(REFLECTION_EXTRACTABLE_DUMMY);
    let type_context =
        TypeContextFactory::new().create_from_class_name(REFLECTION_EXTRACTABLE_DUMMY, None)?;
    let property = |name: &str| reflection.get_property(name).unwrap().ty.clone().unwrap();
    let returns = |name: &str| {
        reflection
            .get_method(name)
            .unwrap()
            .return_type
            .clone()
            .unwrap()
    };
    let nullable = |t| Type::nullable(t).unwrap();
    let cases = [
        (Type::int(), property("builtin"), false),
        (nullable(Type::int()), property("nullableBuiltin"), false),
        (
            Type::array(None, None, IsList::No)?,
            property("array"),
            false,
        ),
        (
            nullable(Type::array(None, None, IsList::No)?),
            property("nullableArray"),
            false,
        ),
        (Type::iterable(None, None)?, property("iterable"), false),
        (
            nullable(Type::iterable(None, None)?),
            property("nullableIterable"),
            false,
        ),
        (Type::object_of(DUMMY), property("class"), false),
        (
            nullable(Type::object_of(DUMMY)),
            property("nullableClass"),
            false,
        ),
        (
            Type::object_of(REFLECTION_EXTRACTABLE_DUMMY),
            property("self"),
            true,
        ),
        (
            nullable(Type::object_of(REFLECTION_EXTRACTABLE_DUMMY)),
            property("nullableSelf"),
            true,
        ),
        (
            Type::object_of(REFLECTION_EXTRACTABLE_DUMMY),
            returns("getStatic"),
            true,
        ),
        (
            nullable(Type::object_of(REFLECTION_EXTRACTABLE_DUMMY)),
            returns("getNullableStatic"),
            true,
        ),
        (
            Type::object_of(REFLECTION_EXTRACTABLE_DUMMY),
            returns("getSelfOrStatic"),
            true,
        ),
        (
            nullable(Type::object_of(REFLECTION_EXTRACTABLE_DUMMY)),
            returns("getNullableSelfOrStatic"),
            true,
        ),
        (Type::object_of(ABSTRACT_DUMMY), property("parent"), true),
        (
            nullable(Type::object_of(ABSTRACT_DUMMY)),
            property("nullableParent"),
            true,
        ),
        (Type::enum_of(DUMMY_ENUM, None)?, property("enum"), false),
        (
            nullable(Type::enum_of(DUMMY_ENUM, None)?),
            property("nullableEnum"),
            false,
        ),
        (
            Type::enum_of(DUMMY_BACKED_ENUM, None)?,
            property("backedEnum"),
            false,
        ),
        (
            nullable(Type::enum_of(DUMMY_BACKED_ENUM, None)?),
            property("nullableBackedEnum"),
            false,
        ),
        (
            Type::object_of(DUMMY_BACKED_ENUM_INTERFACE),
            property("backedEnumInterface"),
            false,
        ),
        (
            Type::union(vec![Type::int(), Type::string()])?,
            property("union"),
            false,
        ),
        (
            Type::intersection(vec![
                Type::object_of("Traversable"),
                Type::object_of("Stringable"),
            ])?,
            property("intersection"),
            false,
        ),
    ];
    for (expected, reflection_type, with_context) in cases {
        let context = with_context.then_some(&*type_context);
        assert_eq!(
            expected,
            resolver.resolve(&Subject::Type(&reflection_type), context)?,
            "for {reflection_type}"
        );
    }
    Ok(())
}

#[test]
fn testCannotResolveNonProperReflectionType() {
    let info = class(DUMMY);
    let e = ReflectionTypeResolver
        .resolve(&Subject::Class(&info), None)
        .unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException"
    );
}

#[test]
fn testCannotResolveStaticKeywordWithoutTypeContext() {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let subject = info
        .get_method("getStatic")
        .unwrap()
        .return_type
        .clone()
        .unwrap();
    let e = ReflectionTypeResolver
        .resolve(&Subject::Type(&subject), None)
        .unwrap_err();
    assert_eq!(e.class(), INVALID_ARGUMENT);
}

#[test]
fn testResolveSelfKeywordWithoutTypeContext() {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let subject = info.get_property("self").unwrap().ty.clone().unwrap();
    let e = ReflectionTypeResolver
        .resolve(&Subject::Type(&subject), None)
        .unwrap_err();
    assert_eq!(e.class(), INVALID_ARGUMENT);
}

#[test]
fn testResolveParentKeywordsWithoutTypeContext() {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let subject = info.get_property("parent").unwrap().ty.clone().unwrap();
    let e = ReflectionTypeResolver
        .resolve(&Subject::Type(&subject), None)
        .unwrap_err();
    assert_eq!(e.class(), INVALID_ARGUMENT);
}
