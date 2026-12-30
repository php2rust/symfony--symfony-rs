//! The exceptions of this crate as PHP objects: the serialized text is that
//! of PHP 8.4 for an exception with an empty file and the line 0.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::serialize::{Classes, serialize};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_http::exception_object::ExceptionObject;
use php2rs_rustfony_security_http::login_link::exception::invalid_login_link_authentication;
use php2rs_rustfony_security_http::php::allow_classes;
use rstest::{fixture, rstest};

const SERIALIZED: &str = concat!(
    "O:91:\"Symfony\\Component\\Security\\Http\\LoginLink\\Exception\\",
    "InvalidLoginLinkAuthenticationException\":5:{i:0;N;i:1;i:0;i:2;",
    "s:34:\"Login link could not be validated.\";i:3;s:0:\"\";i:4;i:0;}",
);

#[fixture]
fn exception() -> Value {
    ExceptionObject::value(invalid_login_link_authentication(
        "Login link could not be validated.",
        None,
    ))
}

#[fixture]
fn unserialized() -> Value {
    let mut classes = Classes::new();
    allow_classes(&mut classes);
    symfony_security_core::php::unserialize(SERIALIZED.as_bytes(), &classes)
        .unwrap()
        .unwrap()
}

#[rstest]
fn login_link_exception_is_serialized(exception: Value) {
    assert_eq!(SERIALIZED.as_bytes(), serialize(&exception).as_bytes());
}

#[rstest]
fn login_link_exception_is_unserialized(unserialized: Value) {
    assert_eq!(SERIALIZED.as_bytes(), serialize(&unserialized).as_bytes());
}

#[rstest]
#[case::message_key("getMessageKey", Value::from("Invalid or expired login link."))]
#[case::message_data("getMessageData", Value::Array(PhpArray::new()))]
#[case::message("getMessage", Value::from("Login link could not be validated."))]
fn unserialized_login_link_exception_has_the_method(
    unserialized: Value,
    #[case] method: &str,
    #[case] expected: Value,
) {
    let Value::Object(object) = unserialized else {
        panic!("not an object");
    };
    assert_eq!(expected, object.call_method(method, &[]).unwrap().unwrap());
}
