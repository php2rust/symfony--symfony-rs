//! RequestAttributeValueResolverTest.php at symfony/http-kernel v8.2.3.
//! Names and assertions are PHPUnit's; a data provider's sets run in one
//! test.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/RequestAttributeValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::exception::{instance_of, message_of};
use php2rs_rustfony_http_kernel::value_resolver::RequestAttributeValueResolver;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

const NEAR_MISS: &str = "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException";
const NOT_FOUND: &str = "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException";

fn request_with(name: &str, value: Value) -> RequestHandle {
    let request = Handle::new(Request::default());
    request.with_mut(|r| r.attributes_mut().set(name, value));
    request
}

/// The resolved values, or `Err` for a `NotFoundHttpException`.
fn resolve(name: &str, value: Value, type_name: &str, has_default: bool) -> Result<Vec<Value>, ()> {
    let request = request_with(name, value);
    let metadata = ArgumentMetadata::simple(name, Some(type_name), false, has_default, Value::Null);
    RequestAttributeValueResolver
        .resolve(&request, &metadata)
        .map_err(|e| {
            assert!(instance_of(e.as_ref(), NOT_FOUND), "{e}");
        })
}

#[test]
fn testValidIntWithinRangeWorks() {
    assert_eq!(
        Ok(vec![Value::Int(123)]),
        resolve("id", Value::string("123"), "int", false)
    );
}

#[test]
fn testInvalidStringBecomes404() {
    assert!(resolve("id", Value::string("abc"), "int", false).is_err());
}

#[test]
fn testOutOfRangeIntBecomes404() {
    // one more than PHP_INT_MAX on 64-bit (string input)
    assert!(resolve("id", Value::string("9223372036854775808"), "int", false).is_err());
}

#[test]
fn testNullableIntAllowsNull() {
    assert_eq!(
        Ok(vec![Value::Null]),
        resolve("id", Value::Null, "int", true)
    );
}

/// A zero-padded decimal (e.g. "06" from a {month} placeholder with a
/// "\d+" requirement) must resolve to its int value instead of becoming a
/// 404.
#[test]
fn testLeadingZeroIntIsAccepted() {
    for (value, expected) in [("06", 6), ("007", 7), ("08", 8), ("00", 0), ("-06", -6)] {
        assert_eq!(
            Ok(vec![Value::Int(expected)]),
            resolve("id", Value::string(value), "int", false)
        );
    }
}

#[test]
fn testLeadingZeroOutOfRangeIntBecomes404() {
    // leading zero in front of (PHP_INT_MAX + 1) must still overflow, not
    // silently truncate
    assert!(resolve("id", Value::string("09223372036854775808"), "int", false).is_err());
}

#[test]
fn testFloatIsCoerced() {
    for (value, expected) in [("1.5", 1.5), ("06", 6.0)] {
        assert_eq!(
            Ok(vec![Value::Float(expected)]),
            resolve("price", Value::string(value), "float", false)
        );
    }
}

#[test]
fn testInvalidFloatBecomes404() {
    assert!(resolve("price", Value::string("abc"), "float", false).is_err());
}

#[test]
fn testBoolUsesStrictValidation() {
    for (value, expected) in [("1", true), ("0", false), ("true", true), ("false", false)] {
        assert_eq!(
            Ok(vec![Value::Bool(expected)]),
            resolve("active", Value::string(value), "bool", false)
        );
    }
}

#[test]
fn testNonTokenBoolBecomes404() {
    // unlike PHP's coercion (any non-empty string is true), bool keeps
    // strict token validation
    assert!(resolve("active", Value::string("banana"), "bool", false).is_err());
}

#[rstest]
#[case::exact_float_string(Value::string("1.0"), 1)]
#[case::exact_scientific_notation(Value::string("1e3"), 1000)]
#[case::exact_float(Value::Float(42.0), 42)]
#[case::php_int_max(Value::string("9223372036854775807"), i64::MAX)]
#[case::php_int_min(Value::string("-9223372036854775808"), i64::MIN)]
fn testLosslessIntIsAccepted(#[case] value: Value, #[case] expected: i64) {
    assert_eq!(
        Ok(vec![Value::Int(expected)]),
        resolve("id", value, "int", false)
    );
}

#[rstest]
#[case::fractional_float_string(Value::string("1.5"))]
#[case::negative_fractional_float_string(Value::string("-1.5"))]
#[case::fractional_scientific_notation(Value::string("1e-1"))]
#[case::fractional_float(Value::Float(1.5))]
#[case::float_overflow(Value::Float(1e20))]
#[case::scientific_notation_overflow(Value::string("1e20"))]
#[case::php_int_max_plus_1(Value::string("9223372036854775808"))]
#[case::infinite_float(Value::Float(f64::INFINITY))]
#[case::nan_float(Value::Float(f64::NAN))]
fn testFractionalAndOutOfRangeIntBecomes404(#[case] value: Value) {
    assert!(resolve("id", value, "int", false).is_err());
}

/// `new \ArrayObject()`.
#[derive(Debug)]
struct ArrayObject;

impl PhpObject for ArrayObject {
    fn class(&self) -> &'static str {
        "ArrayObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["ArrayObject", "Countable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// `assertSame([$value], $resolver->resolve(...))` for an argument typed
/// `$type_name`.
#[track_caller]
fn assert_object_returned(name: &str, value: &Object, type_name: &str) {
    let resolved = resolve(name, Value::Object(value.clone()), type_name, false).unwrap();
    assert_eq!(1, resolved.len());
    assert!(
        resolved[0]
            .as_object()
            .is_some_and(|object| Arc::ptr_eq(object, value))
    );
}

#[test]
fn testInstanceOfClassTypeIsReturned() {
    assert_object_returned("dto", &(Arc::new(ArrayObject) as Object), "ArrayObject");
}

#[test]
fn testInstanceOfInterfaceTypeIsReturned() {
    assert_object_returned("dto", &(Arc::new(ArrayObject) as Object), "Countable");
}

#[test]
fn testNonObjectForClassTypeAbstains() {
    let request = request_with("dto", Value::string("abc"));
    let metadata = ArgumentMetadata::simple("dto", Some("stdClass"), false, false, Value::Null);

    let e = RequestAttributeValueResolver
        .resolve(&request, &metadata)
        .unwrap_err();

    assert!(instance_of(e.as_ref(), NEAR_MISS));
    assert_eq!(
        "The \"dto\" request attribute holds a \"string\", which cannot be passed to a parameter typed \"stdClass\".",
        message_of(e.as_ref()).to_string_lossy()
    );
}

/// A mismatching object must be passed through: a listener on
/// `kernel.controller_arguments` can still replace it, as `ErrorListener`
/// does when it turns the "exception" attribute into the
/// `FlattenException` the error controller expects.
#[test]
fn testObjectOfAnotherClassIsReturned() {
    assert_object_returned(
        "exception",
        &(Arc::new(GenericObject::new("Exception", PhpArray::new())) as Object),
        "stdClass",
    );
}
