//! SerializedPathTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/SerializedPathTest.php

use symfony_property_access::PropertyPath;
use symfony_serializer::attribute::SerializedPath;
use symfony_serializer::exception::Class;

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
