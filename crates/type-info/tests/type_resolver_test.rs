//! Port of TypeResolverTest.php.
//!
//! The stubs of `testUseProperResolver()` are resolvers that return a
//! fixed type.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/TypeResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::reflection::{Function, Subject};
use php2rs_rustfony_type_info::type_context::TypeContext;
use php2rs_rustfony_type_info::type_resolver::{
    REFLECTION_FUNCTION_ABSTRACT, REFLECTION_PARAMETER, REFLECTION_PROPERTY, REFLECTION_TYPE,
    STRING, TypeResolver, TypeResolverInterface,
};
use php2rs_rustfony_type_info::{Exception, Type};

use crate::common::{DUMMY, TestResult, class, php_function};

/// `createStub(TypeResolverInterface::class)` returning `Type::template($name)`.
struct Stub(&'static str);

impl TypeResolverInterface for Stub {
    fn resolve(&self, _: &Subject<'_>, _: Option<&TypeContext>) -> Result<Type, Exception> {
        Ok(Type::template(self.0, None))
    }
}

#[test]
fn testCannotFindResolver() {
    let resolver = TypeResolver::create(Some(vec![]));
    let e = resolver
        .resolve(&Subject::Value(&Value::Int(1)), None)
        .unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException"
    );
    assert_eq!(e.message(), "Cannot find any resolver for \"int\" type.");
}

#[test]
fn testUseProperResolver() -> TestResult {
    let resolver = TypeResolver::create(Some(vec![
        (STRING.to_owned(), Arc::new(Stub("STRING"))),
        (
            REFLECTION_TYPE.to_owned(),
            Arc::new(Stub("REFLECTION_TYPE")),
        ),
        (
            REFLECTION_PARAMETER.to_owned(),
            Arc::new(Stub("REFLECTION_PARAMETER")),
        ),
        (
            REFLECTION_PROPERTY.to_owned(),
            Arc::new(Stub("REFLECTION_PROPERTY")),
        ),
        (
            REFLECTION_FUNCTION_ABSTRACT.to_owned(),
            Arc::new(Stub("REFLECTION_RETURN_TYPE")),
        ),
    ]));
    let info = class(DUMMY);
    let id = info.get_property("id").unwrap();
    let set_id = info.get_method("setId").unwrap();
    let strtoupper = php_function("strtoupper");

    assert_eq!(
        Type::template("STRING", None),
        resolver.resolve(&Subject::String("foo"), None)?
    );
    assert_eq!(
        Type::template("REFLECTION_TYPE", None),
        resolver.resolve(&Subject::Type(id.ty.as_ref().unwrap()), None)?
    );
    assert_eq!(
        Type::template("REFLECTION_PARAMETER", None),
        resolver.resolve(
            &Subject::Parameter {
                function: Function::Method(set_id),
                parameter: &set_id.parameters[0],
            },
            None
        )?
    );
    assert_eq!(
        Type::template("REFLECTION_PROPERTY", None),
        resolver.resolve(&Subject::Property(id), None)?
    );
    assert_eq!(
        Type::template("REFLECTION_RETURN_TYPE", None),
        resolver.resolve(&Subject::Function(Function::Method(set_id)), None)?
    );
    assert_eq!(
        Type::template("REFLECTION_RETURN_TYPE", None),
        resolver.resolve(
            &Subject::Function(Function::Function {
                function: &strtoupper,
                scope_class: None,
            }),
            None
        )?
    );
    Ok(())
}

#[test]
fn testResolve() -> TestResult {
    let resolver = TypeResolver::create(None);

    assert_eq!(
        Type::bool(),
        resolver.resolve(&Subject::String("bool"), None)?
    );
    let dummy = class(DUMMY);
    let id = dummy.get_property("id").unwrap();
    assert_eq!(
        Type::int(),
        resolver.resolve(&Subject::Type(id.ty.as_ref().unwrap()), None)?
    );
    let set_id = dummy.get_method("setId").unwrap();
    assert_eq!(
        Type::int(),
        resolver.resolve(
            &Subject::Parameter {
                function: Function::Method(set_id),
                parameter: &set_id.parameters[0],
            },
            None
        )?
    );
    assert_eq!(Type::int(), resolver.resolve(&Subject::Property(id), None)?);
    assert_eq!(
        Type::void(),
        resolver.resolve(&Subject::Function(Function::Method(set_id)), None)?
    );
    let strtoupper = php_function("strtoupper");
    assert_eq!(
        Type::string(),
        resolver.resolve(
            &Subject::Function(Function::Function {
                function: &strtoupper,
                scope_class: None,
            }),
            None
        )?
    );
    Ok(())
}
