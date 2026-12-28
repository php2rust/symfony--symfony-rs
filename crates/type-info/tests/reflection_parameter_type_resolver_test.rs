//! Port of ReflectionParameterTypeResolverTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/ReflectionParameterTypeResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_rustfony_type_info::Type;
use php2rs_rustfony_type_info::reflection::{Function, Subject};
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;
use php2rs_rustfony_type_info::type_resolver::{
    ReflectionParameterTypeResolver, ReflectionTypeResolver, TypeResolverInterface,
};

use crate::common::{
    REFLECTION_EXTRACTABLE_DUMMY, REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT,
    REFLECTION_EXTRACTABLE_TRAIT, TestResult, class, php_function,
};

const UNSUPPORTED: &str = "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException";

fn resolver() -> ReflectionParameterTypeResolver {
    ReflectionParameterTypeResolver::new(
        Arc::new(ReflectionTypeResolver),
        Arc::new(TypeContextFactory::new()),
    )
}

/// `$reflectionClass->getMethod($method)->getParameters()[0]`.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn first_parameter<'a>(info: &'a ClassInfo, method: &str) -> Subject<'a> {
    let method = info.get_method(method).unwrap();
    Subject::Parameter {
        function: Function::Method(method),
        parameter: &method.parameters[0],
    }
}

#[test]
fn testCannotResolveNonReflectionParameter() {
    let e = resolver()
        .resolve(&Subject::Value(&Value::Int(123)), None)
        .unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
}

#[test]
fn testCannotResolveReflectionParameterWithoutType() {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    let e = resolver()
        .resolve(&first_parameter(&info, "setNothing"), None)
        .unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
}

#[test]
fn testCannotResolveReflectionParameterWithoutTypeOnFunction() {
    let fclose = php_function("fclose");
    let subject = Subject::Parameter {
        function: Function::Function {
            function: &fclose,
            scope_class: None,
        },
        parameter: &fclose.parameters[0],
    };
    let e = resolver().resolve(&subject, None).unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
    assert_eq!(e.message(), "Cannot resolve type for \"fclose($stream)\".");
}

#[test]
fn testResolve() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    assert_eq!(
        Type::int(),
        resolver().resolve(&first_parameter(&info, "setBuiltin"), None)?
    );
    Ok(())
}

#[test]
fn testResolveOptionalParameter() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    assert_eq!(
        Type::nullable(Type::int())?,
        resolver().resolve(&first_parameter(&info, "setOptional"), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromClassWithoutContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_DUMMY);
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_DUMMY),
        resolver().resolve(&first_parameter(&info, "setSelf"), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromTraitWithoutContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_TRAIT);
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_TRAIT),
        resolver().resolve(&first_parameter(&info, "setSelf"), None)?
    );
    Ok(())
}

#[test]
fn testResolveSelfFromTraitWithClassContext() -> TestResult {
    let info = class(REFLECTION_EXTRACTABLE_TRAIT);
    class(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT);
    let type_context = TypeContextFactory::new()
        .create_from_class_name(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT, None)?;
    assert_eq!(
        Type::object_of(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT),
        resolver().resolve(&first_parameter(&info, "setSelf"), Some(&type_context))?
    );
    Ok(())
}
