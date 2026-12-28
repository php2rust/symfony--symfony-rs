//! Tests of the PHP-object glue: tokens and token managers as PHP values.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_csrf::values::{
    CSRF_TOKEN_MANAGER_INTERFACE, token_manager_of, token_manager_value, token_of, token_value,
};
use php2rs_rustfony_security_csrf::{CsrfToken, CsrfTokenManager, CsrfTokenManagerRef, Namespace};

fn manager() -> CsrfTokenManagerRef {
    Arc::new(CsrfTokenManager::new(
        None,
        None,
        Namespace::String("ns_".to_owned()),
    ))
}

#[test]
fn token_is_a_stringable_object() {
    let value = token_value(CsrfToken::new("id", Some("secret")));
    let object = value
        .as_object()
        .map(|o| (o.class().to_owned(), o.to_php_string()));

    assert_eq!(
        object,
        Some((
            "Symfony\\Component\\Security\\Csrf\\CsrfToken".to_owned(),
            Some("secret".into())
        ))
    );
    assert_eq!(token_of(&value), Some(CsrfToken::new("id", Some("secret"))));
}

#[test]
fn manager_value_keeps_identity_and_class() {
    let value = token_manager_value(manager());
    let other = token_manager_value(manager());

    assert!(value.identical(&value.clone()));
    assert!(!value.identical(&other));
    assert!(
        value
            .as_object()
            .is_some_and(|o| o.instance_of(CSRF_TOKEN_MANAGER_INTERFACE))
    );
    assert_eq!(
        value.as_object().map(|o| o.class().to_owned()),
        Some("Symfony\\Component\\Security\\Csrf\\CsrfTokenManager".to_owned())
    );
    assert!(token_manager_of(&value).is_some());
}

#[test]
fn manager_methods_are_callable() -> Result<(), php2rs_compatibility_tools::value::Thrown> {
    let value = token_manager_value(manager());
    let object = value.as_object().ok_or_else(|| {
        php2rs_compatibility_tools::value::Thrown::new("LogicException", "not an object", 0)
    })?;

    let token = object
        .call_method("getToken", &[Value::from("form")])
        .unwrap_or_else(|| Ok(Value::Null))?;
    let valid = object
        .call_method("isTokenValid", std::slice::from_ref(&token))
        .unwrap_or_else(|| Ok(Value::Null))?;
    let removed = object
        .call_method("removeToken", &[Value::from("form")])
        .unwrap_or_else(|| Ok(Value::Null))?;

    assert_eq!(
        token_of(&token).map(|t| t.get_id().to_owned()),
        Some("form".to_owned())
    );
    assert_eq!(valid, Value::Bool(true));
    assert!(matches!(removed, Value::String(_)));
    Ok(())
}
