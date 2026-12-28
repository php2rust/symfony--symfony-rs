//! Port of CallbackTransformerTest.php.
//!
//! Upstream: symfony/form Tests/CallbackTransformerTest.php

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::{CallbackTransformer, DataTransformerInterface};

/// `$value.$suffix`.
fn concat(value: &Value, suffix: &str) -> Value {
    let mut bytes = value
        .to_php_string()
        .unwrap_or_default()
        .as_bytes()
        .to_vec();
    bytes.extend_from_slice(suffix.as_bytes());
    Value::String(PhpString::from(bytes))
}

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = CallbackTransformer::new(
        |value| Ok(concat(value, " has been transformed")),
        |value| Ok(concat(value, " has reversely been transformed")),
    );

    assert_eq!(
        Value::from("foo has been transformed"),
        transformer.transform(&Value::from("foo"))?
    );
    assert_eq!(
        Value::from("bar has reversely been transformed"),
        transformer.reverse_transform(&Value::from("bar"))?
    );
    Ok(())
}
