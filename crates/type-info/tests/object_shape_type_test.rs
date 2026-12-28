//! Port of ObjectShapeTypeTest.php.
//!
//! The anonymous classes are [`Instance`] objects: declared properties
//! with their visibility, initialized or not.
//!
//! Upstream: symfony/type-info Tests/Type/ObjectShapeTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Visibility;
use php2rs_rustfony_type_info::ty::ObjectShapeType;
use php2rs_rustfony_type_info::{Type, TypeIdentifier};

use crate::common::{Instance, TestResult, arr, i, item, k, s, std_object};

#[test]
fn testGetTypeIdentifier() {
    let t = Type::ObjectShape(ObjectShapeType::new(vec![(
        k("foo"),
        item(Type::bool(), false),
    )]));
    assert_eq!(t.get_type_identifier(), Some(TypeIdentifier::Object));
    let t = Type::ObjectShape(ObjectShapeType::new(vec![]));
    assert_eq!(t.get_type_identifier(), Some(TypeIdentifier::Object));
}

#[test]
fn testGetShapeIsSortedByKey() {
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::bool(), false)),
        (k("bar"), item(Type::string(), true)),
    ]);
    assert_eq!(
        t.get_shape(),
        [
            (k("bar"), item(Type::string(), true)),
            (k("foo"), item(Type::bool(), false)),
        ]
    );
}

#[test]
fn testIsIdentifiedByObject() {
    let t = Type::ObjectShape(ObjectShapeType::new(vec![(
        k("foo"),
        item(Type::bool(), false),
    )]));
    assert!(t.is_identified_by(&[TypeIdentifier::Object.into()]));
    assert!(t.is_identified_by(&["object".into()]));
    assert!(t.is_identified_by(&[TypeIdentifier::Int.into(), TypeIdentifier::Object.into()]));
    assert!(!t.is_identified_by(&[TypeIdentifier::Array.into()]));
    assert!(!t.is_identified_by(&[TypeIdentifier::String.into()]));
    assert!(
        Type::ObjectShape(ObjectShapeType::new(vec![]))
            .is_identified_by(&[TypeIdentifier::Object.into()])
    );
}

#[test]
fn testEmptyShape() -> TestResult {
    let t = ObjectShapeType::new(vec![]);
    assert_eq!(t.get_shape(), []);
    assert_eq!(t.to_string(), "object{}");
    assert!(t.accepts(&std_object(&[]))?);
    assert!(!t.accepts(&std_object(&[(k("foo"), Value::Bool(true))]))?);
    assert!(!t.accepts(&s("string"))?);
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let yes = Value::Bool(true);
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::bool(), false)),
        (k("bar"), item(Type::string(), true)),
    ]);
    assert!(!t.accepts(&s("string"))?);
    assert!(!t.accepts(&std_object(&[]))?);
    assert!(!t.accepts(&std_object(&[(k("foo"), s("string"))]))?);
    assert!(!t.accepts(&std_object(&[
        (k("foo"), yes.clone()),
        (k("other"), s("string"))
    ]))?);
    assert!(!t.accepts(&arr(&[(k("foo"), yes.clone())]))?);
    assert!(!t.accepts(&arr(&[(k("foo"), yes.clone()), (k("bar"), s("string"))]))?);
    assert!(t.accepts(&std_object(&[(k("foo"), yes.clone())]))?);
    assert!(t.accepts(&std_object(&[(k("foo"), yes), (k("bar"), s("string"))]))?);
    Ok(())
}

fn public_foo_private_bar() -> Value {
    Instance::object(&[
        ("foo", Visibility::Public, "bool", Some(Value::Bool(true))),
        ("bar", Visibility::Private, "string", Some(s("hidden"))),
    ])
}

fn uninitialized_foo() -> Value {
    Instance::object(&[
        ("foo", Visibility::Public, "string", None),
        ("bar", Visibility::Public, "bool", Some(Value::Bool(true))),
    ])
}

#[test]
fn testAcceptsRejectsRequiredNonPublicProperty() -> TestResult {
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::bool(), false)),
        (k("bar"), item(Type::string(), false)),
    ]);
    assert!(!t.accepts(&public_foo_private_bar())?);
    Ok(())
}

#[test]
fn testAcceptsIgnoresNonPublicProperty() -> TestResult {
    let t = ObjectShapeType::new(vec![(k("foo"), item(Type::bool(), false))]);
    assert!(t.accepts(&public_foo_private_bar())?);
    Ok(())
}

#[test]
fn testAcceptsRejectsUninitializedRequiredProperty() -> TestResult {
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::string(), false)),
        (k("bar"), item(Type::bool(), false)),
    ]);
    assert!(!t.accepts(&uninitialized_foo())?);
    Ok(())
}

#[test]
fn testAcceptsAllowsUninitializedOptionalProperty() -> TestResult {
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::string(), true)),
        (k("bar"), item(Type::bool(), false)),
    ]);
    assert!(t.accepts(&uninitialized_foo())?);
    Ok(())
}

#[test]
fn testAcceptsWithOptionalKeyOmitted() -> TestResult {
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::bool(), false)),
        (k("bar"), item(Type::string(), true)),
    ]);
    assert!(t.accepts(&std_object(&[(k("foo"), Value::Bool(true))]))?);
    assert!(t.accepts(&std_object(&[
        (k("foo"), Value::Bool(true)),
        (k("bar"), s("baz"))
    ]))?);
    assert!(!t.accepts(&std_object(&[]))?);
    Ok(())
}

#[test]
fn testToString() {
    let t = ObjectShapeType::new(vec![(i(1), item(Type::bool(), false))]);
    assert_eq!(t.to_string(), "object{'1': bool}");
    let t = ObjectShapeType::new(vec![
        (i(2), item(Type::int(), true)),
        (i(1), item(Type::bool(), false)),
    ]);
    assert_eq!(t.to_string(), "object{'1': bool, '2'?: int}");
    let t = ObjectShapeType::new(vec![
        (k("foo"), item(Type::bool(), false)),
        (k("bar"), item(Type::string(), true)),
    ]);
    assert_eq!(t.to_string(), "object{'bar'?: string, 'foo': bool}");
    let t = ObjectShapeType::new(vec![
        (k("it's"), item(Type::bool(), false)),
        (k("a\\"), item(Type::int(), false)),
    ]);
    assert_eq!(t.to_string(), "object{'a\\\\': int, 'it\\'s': bool}");
}
