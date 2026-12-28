//! SerializedPathTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/SerializedPathTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::attribute::SerializedPath;
use php2rs_rustfony_serializer::exception::Class;
use symfony_property_access::PropertyPath;

#[test]
fn testEmptyStringSerializedPathParameter() {
    let error = SerializedPath::new("").unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert_eq!(
        error.message,
        "Parameter given to \"Symfony\\Component\\Serializer\\Attribute\\SerializedPath\" must be a valid property path."
    );
}

#[test]
fn testSerializedPath() {
    let path = "[one][two]";
    let serialized_path = SerializedPath::new(path).unwrap();
    let property_path = PropertyPath::new(path).unwrap();
    assert_eq!(serialized_path.serialized_path, property_path);
}

#[test]
fn testInvalidGroupOption() {
    let groups = Value::Array(php_array!["fine", StdClass::object(PhpArray::new())]);
    let error = SerializedPath::with_groups("foo", &groups).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert!(error.message.contains(
        "Parameter \"groups\" given to \"Symfony\\Component\\Serializer\\Attribute\\SerializedPath\" must be a string or an array of non-empty strings, \"stdClass\" given"
    ));
}
