//! Port of ReflectionPropertyTypeResolverTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/ReflectionPropertyTypeResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::Type;
use php2rs_rustfony_type_info::reflection::Subject;
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;
use php2rs_rustfony_type_info::type_resolver::{
    ReflectionPropertyTypeResolver, ReflectionTypeResolver, TypeResolverInterface,
};

use crate::common::{
    REFLECTION_EXTRACTABLE_DUMMY, REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT,
    REFLECTION_EXTRACTABLE_TRAIT, TestResult, class,
};

const UNSUPPORTED: &str = "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException";

fn resolver() -> ReflectionPropertyTypeResolver {
    ReflectionPropertyTypeResolver::new(
        Arc::new(ReflectionTypeResolver),
        Arc::new(TypeContextFactory::new()),
    )
}

#[test]
fn testCannotResolveNonReflectionProperty() {
    let e = resolver()
        .resolve(&Subject::Value(&Value::Int(123)), None)
        .unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
}

#[test]
fn testCannotResolveReflectionPropertyWithoutType() {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let property = info.get_property("nothing").unwrap();
    let e = resolver()
        .resolve(&Subject::Property(property), None)
        .unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
}

#[test]
fn testResolve() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let property = info.get_property("builtin").unwrap();
    assert_eq!(
        Type::int(),
        resolver().resolve(&Subject::Property(property), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromClassWithoutContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let property = info.get_property("self").unwrap();
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_DUMMY),
        resolver().resolve(&Subject::Property(property), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromTraitWithoutContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_TRAIT);
    let property = info.get_property("self").unwrap();
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_TRAIT),
        resolver().resolve(&Subject::Property(property), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromTraitWithClassContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_TRAIT);
    let property = info.get_property("self").unwrap();
    class(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT);
    let type_context = TypeContextFactory::new()
        .create_from_class_name(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT, None)?;
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT),
        resolver().resolve(&Subject::Property(property), Some(&type_context))?
    );
    Ok(())
}
