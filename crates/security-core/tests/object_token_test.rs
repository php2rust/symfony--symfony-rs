//! A token of an application's own class: a PHP object that implements
//! `TokenInterface`.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_security_core::authentication::token::TokenRef;
use php2rs_rustfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, token_of, token_value,
};
use php2rs_rustfony_security_core::user::user_interface::user_value;

use crate::common::user;

/// A token of an application that keeps its attributes and its user.
#[derive(Debug, Default)]
struct OwnToken(Mutex<(PhpArray, Value)>);

impl PhpObject for OwnToken {
    fn class(&self) -> &'static str {
        "App\\Token"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == TOKEN_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut state = self.0.lock().unwrap();
        Some(Ok(match name {
            "getUserIdentifier" => "own".into(),
            "getRoleNames" => php_array!["ROLE_A", "ROLE_B"].into(),
            "getUser" => state.1.clone(),
            "setUser" => {
                state.1 = arguments[0].clone();
                Value::Null
            }
            "getAttributes" => state.0.clone().into(),
            "setAttributes" => {
                state.0 = arguments[0].as_array()?.clone();
                Value::Null
            }
            "getAttribute" => {
                return Some(Err(Thrown::new("InvalidArgumentException", "none", 0)));
            }
            _ => return None,
        }))
    }
}

fn token() -> (Value, TokenRef) {
    let value = Value::new_object(OwnToken::default());
    let token = token_of(&value).unwrap();
    (value, token)
}

#[test]
fn the_methods_are_those_of_the_object() {
    let (_, token) = token();
    let roles = token.get_role_names();
    assert_eq!(
        (token.get_user_identifier(), roles),
        (
            "own".to_owned(),
            vec!["ROLE_A".to_owned(), "ROLE_B".to_owned()]
        )
    );
}

#[test]
fn the_object_gets_the_user() {
    let (value, token) = token();
    token.set_user(user("fabien", None, &[])).unwrap();
    let object = value.as_object().unwrap();
    let given = object.call_method("getUser", &[]).unwrap().unwrap();
    let expected = user_value(&token.get_user().unwrap());
    assert_eq!(given.debug_type(), expected.debug_type());
}

#[test]
fn the_object_gets_the_attributes() {
    let (_, token) = token();
    let attributes = php_array!["a" => 1];
    token.set_attributes(attributes.clone()).unwrap();
    assert_eq!(token.get_attributes(), attributes);
}

#[test]
fn the_exception_of_a_method_goes_up() {
    let (_, token) = token();
    let error = token.get_attribute("a").unwrap_err().to_thrown();
    assert_eq!(error.to_string(), "InvalidArgumentException: none");
}

#[test]
fn a_method_that_the_class_does_not_have_is_an_error() {
    let (_, token) = token();
    let error = token.set_attribute("a", Value::Null).unwrap_err();
    let error = error.to_thrown();
    assert_eq!(
        error.to_string(),
        "Error: Call to undefined method App\\Token::setAttribute()"
    );
}

#[test]
fn proofs_are_optional() {
    let (_, token) = token();
    assert!(token.get_authentication_proofs().is_none());
}

/// `$tokenStorage->getToken()` gives the object that the application has.
#[test]
fn the_value_is_the_object_of_the_application() {
    let (value, token) = token();
    let given = token_value(&token);
    let objects = value.as_object().zip(given.as_object());
    assert!(objects.is_some_and(|(first, second)| Arc::ptr_eq(first, second)));
}
