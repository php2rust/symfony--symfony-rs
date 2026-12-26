//! SerializedNameTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/SerializedNameTest.php

use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use symfony_serializer::attribute::SerializedName;
use symfony_serializer::exception::Class;

#[test]
fn testNotAStringSerializedNameParameter() {
    let error = SerializedName::new("").unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert_eq!(
        error.message,
        "Parameter given to \"Symfony\\Component\\Serializer\\Attribute\\SerializedName\" must be a non-empty string."
    );
}

#[test]
fn testSerializedNameParameters() {
    let foo = SerializedName::new("foo").unwrap();
    assert_eq!(foo.serialized_name, "foo");
}

#[test]
fn testInvalidGroupOption() {
    let groups = Value::Array(php_array!["fine", StdClass::object(PhpArray::new())]);
    let error = SerializedName::with_groups("foo", &groups).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert!(error.message.contains(
        "Parameter \"groups\" given to \"Symfony\\Component\\Serializer\\Attribute\\SerializedName\" must be a string or an array of non-empty strings, \"stdClass\" given"
    ));
}
