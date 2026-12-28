//! DiscriminatorMapTypeTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/DiscriminatorMapTypeTest.php

use php2rs_rustfony_serializer::attribute::DiscriminatorMapType;
use php2rs_rustfony_serializer::exception::Class;

const SELF: &str = "Symfony\\Component\\Serializer\\Tests\\Attribute\\DiscriminatorMapTypeTest";

#[test]
fn testProperties() {
    let attribute = DiscriminatorMapType::new("email", SELF).unwrap();

    assert_eq!("email", attribute.r#type);
    assert_eq!(SELF, attribute.class);
}

#[test]
fn testRejectsEmptyType() {
    let error = DiscriminatorMapType::new("", SELF).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testRejectsEmptyClass() {
    let error = DiscriminatorMapType::new("email", "").unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert!(error.message.contains("Parameter \"class\""));
}
