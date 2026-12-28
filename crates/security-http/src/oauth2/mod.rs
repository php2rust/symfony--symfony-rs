//! OAuth2/: how an OAuth 2.0 client authenticates itself, proves that it holds
//! a key, and presents its access tokens.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_security_core::Error;

pub mod access_token_type;
pub mod client_authentication;
pub mod dpop;
pub mod jws_algorithms;

/// `json_encode($value, JSON_THROW_ON_ERROR)`.
fn json(value: PhpArray) -> Result<String, Error> {
    let encoded = php2rs_compatibility_tools::value::json::encode(&Value::Array(value), 0, 512)
        .map_err(|e| Error::php("JsonException", format!("{e:?}")))?;
    match (encoded.json, encoded.error) {
        (Some(json), None) => Ok(json),
        (_, error) => Err(Error::php("JsonException", format!("{error:?}"))),
    }
}

/// `$options[$name][$key] = $value`.
fn set_in(options: &mut PhpArray, name: &str, key: &str, value: Value) {
    let mut values = match options.get(&php2rs_compatibility_tools::value::Key::from(name)) {
        Some(Value::Array(values)) => values.clone(),
        _ => PhpArray::new(),
    };
    values.insert(key, value);
    options.insert(name, Value::Array(values));
}
