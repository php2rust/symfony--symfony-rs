//! Port of BuiltinTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/BuiltinTypeTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, stream};
use php2rs_rustfony_type_info::TypeIdentifier;
use php2rs_rustfony_type_info::ty::BuiltinType;

use crate::common::s;

fn b(identifier: TypeIdentifier) -> BuiltinType {
    BuiltinType::new(identifier)
}

#[test]
fn testToString() {
    assert_eq!(b(TypeIdentifier::Int).to_string(), "int");
}

#[test]
fn testIsIdentifiedBy() {
    assert!(!b(TypeIdentifier::Int).is_identified_by(&[TypeIdentifier::Array.into()]));
    assert!(b(TypeIdentifier::Int).is_identified_by(&[TypeIdentifier::Int.into()]));
    assert!(!b(TypeIdentifier::Int).is_identified_by(&["array".into()]));
    assert!(b(TypeIdentifier::Int).is_identified_by(&["int".into()]));
    assert!(b(TypeIdentifier::Int).is_identified_by(&["string".into(), "int".into()]));
}

#[test]
fn testIsNullable() {
    assert!(b(TypeIdentifier::Null).is_nullable());
    assert!(b(TypeIdentifier::Mixed).is_nullable());
    assert!(!b(TypeIdentifier::Int).is_nullable());
}

#[test]
fn testAccepts() {
    let empty = Value::Array(PhpArray::new());
    assert!(!b(TypeIdentifier::Array).accepts(&s("string")));
    assert!(b(TypeIdentifier::Array).accepts(&empty));
    assert!(!b(TypeIdentifier::Bool).accepts(&s("string")));
    assert!(b(TypeIdentifier::Bool).accepts(&Value::Bool(true)));
    assert!(!b(TypeIdentifier::Callable).accepts(&s("string")));
    assert!(b(TypeIdentifier::Callable).accepts(&s("strtoupper")));
    assert!(!b(TypeIdentifier::False).accepts(&s("string")));
    assert!(b(TypeIdentifier::False).accepts(&Value::Bool(false)));
    assert!(!b(TypeIdentifier::Float).accepts(&s("string")));
    assert!(b(TypeIdentifier::Float).accepts(&Value::Float(1.23)));
    assert!(!b(TypeIdentifier::Int).accepts(&s("string")));
    assert!(b(TypeIdentifier::Int).accepts(&Value::Int(123)));
    assert!(!b(TypeIdentifier::Iterable).accepts(&s("string")));
    assert!(b(TypeIdentifier::Iterable).accepts(&empty));
    assert!(b(TypeIdentifier::Mixed).accepts(&s("string")));
    assert!(!b(TypeIdentifier::Null).accepts(&s("string")));
    assert!(b(TypeIdentifier::Null).accepts(&Value::Null));
    assert!(!b(TypeIdentifier::Object).accepts(&s("string")));
    assert!(b(TypeIdentifier::Object).accepts(&StdClass::object(PhpArray::new())));
    assert!(!b(TypeIdentifier::Resource).accepts(&s("string")));
    assert!(b(TypeIdentifier::Resource).accepts(&Value::Resource(stream::temp_stream(b""))));
    assert!(!b(TypeIdentifier::String).accepts(&Value::Int(123)));
    assert!(b(TypeIdentifier::String).accepts(&s("string")));
    assert!(!b(TypeIdentifier::True).accepts(&s("string")));
    assert!(b(TypeIdentifier::True).accepts(&Value::Bool(true)));
    assert!(!b(TypeIdentifier::Never).accepts(&s("string")));
    assert!(!b(TypeIdentifier::Void).accepts(&s("string")));
}
