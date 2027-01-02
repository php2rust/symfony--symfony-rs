//! What the bridges' transports do with the HTTP client: send a request,
//! read a response's status code and decoded body, and read PHP arrays.
//! Upstream's bridges write these steps in each `doSend()`; they are
//! here once.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::Response;

use super::SharedHttpClient;
use crate::{Error, Result};

/// `$client->request($method, $url, $options)`.
///
/// # Errors
///
/// What the client throws (a `TransportExceptionInterface`).
pub fn request(
    client: &SharedHttpClient,
    method: &str,
    url: &str,
    options: PhpArray,
) -> Result<Response> {
    client
        .request(method, url.as_bytes(), options)
        .map_err(|error| Error::from_throwable(Box::new(error)))
}

/// `$response->getStatusCode()`, with upstream's
/// `catch (TransportExceptionInterface $e) { throw new
/// TransportException($unreachable, $response, 0, $e); }`.
///
/// # Errors
///
/// A `TransportException` with the message `unreachable`.
pub fn status_code(response: &Response, unreachable: &str) -> Result<i64> {
    response.get_status_code().map_err(|error| {
        Error::http_transport(unreachable, response).with_previous(Arc::new(error))
    })
}

/// `$response->toArray(false)`.
///
/// # Errors
///
/// What `toArray()` throws (a `DecodingExceptionInterface` for a body that
/// is not a JSON array).
pub fn to_array(response: &Response) -> Result<PhpArray> {
    response
        .to_array(false)
        .map_err(|error| Error::from_throwable(Box::new(error)))
}

/// `$response->getContent(false)`.
///
/// # Errors
///
/// What `getContent()` throws.
pub fn content(response: &Response) -> Result<String> {
    response
        .get_content(false)
        .map(|content| content.to_string_lossy().into_owned())
        .map_err(|error| Error::from_throwable(Box::new(error)))
}

/// `($response->getInfo('pause_handler') ?? sleep(...))($seconds)`: lets
/// the client drive the wait when it can, so that a loop does not block
/// the other requests.
///
/// # Errors
///
/// What the handler throws; a `ValueError` for a negative `sleep()`.
pub fn pause(response: &Response, seconds: f64) -> Result<()> {
    use symfony_http_client::callback;

    let handler = response.get_info(Some("pause_handler"));
    if !handler.is_null() {
        callback::call(&handler, &[Value::Float(seconds)])
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        return Ok(());
    }

    // `sleep()` takes an integer: the fraction is lost.
    let seconds = u64::try_from(php2rs_compatibility_tools::value::ops::float_to_int(
        seconds,
    ))
    .map_err(|_| {
        Error::other(
            vec!["ValueError".to_owned(), "Error".to_owned()],
            "sleep(): Argument #1 ($seconds) must be greater than or equal to 0",
        )
    })?;
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    Ok(())
}

/// `$array[$key]` (`null` when it is not set).
#[must_use]
pub fn at<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap_or(&Value::Null)
}

/// `$value[$key]` (`null` when `$value` is not an array or has no such
/// key).
#[must_use]
pub fn get(value: &Value, key: impl Into<Key>) -> &Value {
    match value {
        Value::Array(array) => array.get(&key.into()).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}

/// `(string) $value`, as `sprintf('%s')` writes it (an array is
/// `Array`).
#[must_use]
pub fn text(value: &Value) -> String {
    match value {
        Value::Array(_) => "Array".to_owned(),
        _ => php2rs_compatibility_tools::value::ops::to_string(value)
            .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned()),
    }
}

/// `array_filter($array)`: the entries whose value is truthy.
#[must_use]
pub fn array_filter(array: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (key, value) in array.iter() {
        if value.is_truthy() {
            filtered.insert(key.clone(), value.clone());
        }
    }
    filtered
}

/// `array_filter($array, static fn ($value): bool => !\in_array($value,
/// ['', [], null], true))`: `0`, `'0'` and `false` stay.
#[must_use]
pub fn without_empty(array: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (key, value) in array.iter() {
        let is_empty = match value {
            Value::Null => true,
            Value::String(string) => string.is_empty(),
            Value::Array(array) => array.is_empty(),
            _ => false,
        };
        if !is_empty {
            filtered.insert(key.clone(), value.clone());
        }
    }
    filtered
}

/// `[$key => $value, ...]`.
#[must_use]
pub fn array<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// A string or `null`.
#[must_use]
pub fn nullable(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// `$value ?: $default` of a string (`''` and `'0'` are falsy).
#[must_use]
pub fn str_or(value: &str, default: Value) -> Value {
    if value.is_empty() || value == "0" {
        default
    } else {
        Value::from(value)
    }
}

/// `[$user, $password]` (the `auth_basic` option).
#[must_use]
pub fn auth_basic(user: &str, password: &str) -> Value {
    Value::Array(PhpArray::list(vec![
        Value::from(user),
        Value::from(password),
    ]))
}

/// `preg_match($pattern, $subject) === 1`.
///
/// # Errors
///
/// A `LogicException` when the pattern does not compile (a bug).
pub fn preg_match(pattern: &str, subject: &str) -> Result<bool> {
    let regex = php2rs_compatibility_tools::regex::Pcre::new(pattern.as_bytes())
        .map_err(|e| Error::logic(e.to_string()))?;
    Ok(regex.is_match(subject.as_bytes()).unwrap_or(false))
}

/// `http_build_query($query, '', '&')`.
#[must_use]
pub fn http_build_query(query: &PhpArray) -> String {
    php2rs_compatibility_tools::value::url::http_build_query(query, b"&")
        .map_or_default(|query| String::from_utf8_lossy(&query).into_owned())
}

/// `random_bytes($length)`: bytes from the OS CSPRNG.
///
/// # Errors
///
/// A `Random\RandomException` when the OS gives no randomness.
pub fn random_bytes(length: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|error| {
        Error::other(
            vec!["Random\\RandomException".to_owned(), "Exception".to_owned()],
            format!("Cannot gather sufficient random data: {error}"),
        )
    })?;
    Ok(bytes)
}

/// `filter_var($value, FILTER_VALIDATE_FLOAT, FILTER_NULL_ON_FAILURE)`,
/// `null` as `None`: php-value's `filter_var()` has no float filter.
pub fn validate_float(value: &Value) -> Option<f64> {
    match value {
        Value::Float(_) | Value::Int(_) | Value::Bool(true) => {
            Some(php2rs_compatibility_tools::value::ops::to_float(value))
        }
        Value::String(string) => {
            match php2rs_compatibility_tools::value::numeric::numeric_value(
                string.as_bytes().trim_ascii(),
            )? {
                php2rs_compatibility_tools::value::Number::Int(int) => Some(
                    php2rs_compatibility_tools::value::ops::to_float(&Value::Int(int)),
                ),
                php2rs_compatibility_tools::value::Number::Float(float) => Some(float),
            }
        }
        _ => None,
    }
}

/// `bin2hex(random_bytes($length))`.
///
/// # Errors
///
/// See [`random_bytes`].
pub fn random_hex(length: usize) -> Result<String> {
    Ok(
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::bin2hex(
            &random_bytes(length)?,
        ))
        .into_owned(),
    )
}
