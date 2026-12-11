//! SerializedNameTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/SerializedNameTest.php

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
