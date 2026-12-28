//! Port of ReflectionReturnTypeResolverTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/ReflectionReturnTypeResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::Type;
use php2rs_rustfony_type_info::reflection::{Function, Subject};
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;
use php2rs_rustfony_type_info::type_resolver::{
    ReflectionReturnTypeResolver, ReflectionTypeResolver, TypeResolverInterface,
};

use crate::common::{
    REFLECTION_EXTRACTABLE_DUMMY, REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT,
    REFLECTION_EXTRACTABLE_TRAIT, TestResult, class, php_function,
};

const UNSUPPORTED: &str = "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException";

fn resolver() -> ReflectionReturnTypeResolver {
    ReflectionReturnTypeResolver::new(
        Arc::new(ReflectionTypeResolver),
        Arc::new(TypeContextFactory::new()),
    )
}

#[test]
fn testCannotResolveNonReflectionFunctionAbstract() {
    let e = resolver()
        .resolve(&Subject::Value(&Value::Int(123)), None)
        .unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
}

#[test]
fn testCannotResolveReflectionFunctionAbstractWithoutType() {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let method = info.get_method("getNothing").unwrap();
    let e = resolver()
        .resolve(&Subject::Function(Function::Method(method)), None)
        .unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
}

#[test]
fn testCannotResolveReflectionFunctionWithoutType() {
    let fopen = php_function("fopen");
    let subject = Subject::Function(Function::Function {
        function: &fopen,
        scope_class: None,
    });
    let e = resolver().resolve(&subject, None).unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
    assert_eq!(e.message(), "Cannot resolve type for \"fopen()\".");
}

#[test]
fn testResolve() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let method = info.get_method("getBuiltin").unwrap();
    assert_eq!(
        Type::int(),
        resolver().resolve(&Subject::Function(Function::Method(method)), None)?
    );
    Ok(())
}

#[test]
fn testResolveTentative() -> TestResult {
    let info = class("DateTime");
    let method = info.get_method("getTimezone").unwrap();
    assert_eq!(
        Type::union(vec![Type::object_of("DateTimeZone"), Type::false_type()])?,
        resolver().resolve(&Subject::Function(Function::Method(method)), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromClassWithoutContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let method = info.get_method("getSelf").unwrap();
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_DUMMY),
        resolver().resolve(&Subject::Function(Function::Method(method)), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromTraitWithoutContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_TRAIT);
    let method = info.get_method("getSelf").unwrap();
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_TRAIT),
        resolver().resolve(&Subject::Function(Function::Method(method)), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromTraitWithClassContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_TRAIT);
    let method = info.get_method("getSelf").unwrap();
    class(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT);
    let type_context = TypeContextFactory::new()
        .create_from_class_name(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT, None)?;
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT),
        resolver().resolve(
            &Subject::Function(Function::Method(method)),
            Some(&type_context)
        )?
    );
    Ok(())
}
