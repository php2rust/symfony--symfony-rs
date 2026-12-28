//! Port of Symfony\Bundle\FrameworkBundle\Test\HttpClientAssertionsTrait.php:
//! the assertions a `WebTestCase` makes on the HTTP requests its client's
//! last profile traced (the `http_client` collector).
//!
//! PHP reads the profile from `static::getClient()->getProfile()`; here the
//! caller gives what `getProfile()` returned. A failed `assertTrue()`,
//! `assertFalse()` or `assertCount()` is PHPUnit's
//! `ExpectationFailedException`, with PHPUnit's text after the message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/HttpClientAssertionsTrait.php

use std::sync::PoisonError;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_http_client::data_collector::http_client_data_collector::HttpClientDataCollector;
use symfony_http_kernel::profiler::services::ProfileObject;
use symfony_var_dumper::Data;

use super::phpunit::{AssertionError, fail};

/// The failure of an assertion without a profile.
const NO_PROFILE: &str = "The Profiler must be enabled for the current request. Please ensure to call \"$client->enableProfiler()\" before making the request.";

/// `$profile->getCollector('http_client')->getClients()`.
fn clients(profile: Option<&Value>) -> Result<PhpArray, AssertionError> {
    let Some(profile) = profile
        .filter(|p| p.is_truthy())
        .and_then(ProfileObject::of)
    else {
        return fail(NO_PROFILE);
    };
    let collector = profile.get_collector("http_client").map_err(|e| {
        AssertionError::Thrown(Box::new(Thrown::new(
            symfony_http_kernel::exception::class_of(&*e),
            e.to_string(),
            0,
        )))
    })?;
    let collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(http_client) = collector.as_any().downcast_ref::<HttpClientDataCollector>() else {
        return Err(AssertionError::Thrown(Box::new(Thrown::new(
            "Error",
            "The http_client collector is not an HttpClientDataCollector.",
            0,
        ))));
    };
    Ok(http_client.get_clients())
}

/// `$clients[$httpClientId]['traces']`, after the registration check.
fn traces(clients: &PhpArray, http_client_id: &str) -> Result<Vec<PhpArray>, AssertionError> {
    let Some(client) = clients.get(&Key::from(http_client_id)) else {
        return fail(format!(
            "HttpClient \"{http_client_id}\" is not registered."
        ));
    };
    Ok(client
        .as_array()
        .and_then(|c| c.get(&Key::from("traces")))
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |traces| {
            traces
                .values()
                .filter_map(|t| t.as_array().cloned())
                .collect()
        }))
}

/// `$array[$key]`, `null` when missing.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `$data[$key]` of a `Data` value (`offsetGet()`), `null` for another
/// value.
fn data_get(data: &Value, key: &str) -> Value {
    Data::from_value(data).map_or(Value::Null, |d| d.get(&Key::from(key)))
}

/// `$data->getValue(true)` of a `Data` value; the value itself otherwise.
fn data_value(value: &Value) -> Value {
    Data::from_value(value).map_or_else(|| value.clone(), |d| d.get_value(true))
}

/// Whether the trace is a request to `url` with `method`.
fn is_request(trace: &PhpArray, url: &str, method: &str) -> bool {
    let url = Value::from(url);
    let info_url = data_get(&get(trace, "info"), "url");
    (url.identical(&info_url) || url.identical(&get(trace, "url")))
        && Value::from(method).identical(&get(trace, "method"))
}

/// Whether the trace's body (or JSON) is `expected_body`.
fn body_matches(trace: &PhpArray, expected_body: &Value) -> bool {
    let options = get(trace, "options");
    let body = data_get(&options, "body");
    let json = data_get(&options, "json");
    let actual_body = if !body.is_null() && json.is_null() {
        if matches!(body, Value::String(_)) {
            body
        } else {
            data_value(&body)
        }
    } else if body.is_null() && !json.is_null() {
        data_value(&json)
    } else {
        Value::Null
    };
    expected_body.identical(&actual_body)
}

/// Whether the trace has each of `expected_headers`.
fn headers_match(trace: &PhpArray, expected_headers: &PhpArray) -> bool {
    let headers = data_get(&get(trace, "options"), "headers");
    let headers = if headers.is_null() {
        PhpArray::new()
    } else {
        data_value(&headers).as_array().cloned().unwrap_or_default()
    };
    let mut actual_headers = PhpArray::new();
    for (name, value) in headers.iter() {
        if let Key::Int(_) = name {
            // a scoped client records its headers as raw "Name: value" lines
            let line = value.to_php_string().unwrap_or_default();
            let line = line.as_bytes();
            let (name, value) = match line.iter().position(|&b| b == b':') {
                Some(i) => (&line[..i], &line[i + 1..]),
                None => (line, &b""[..]),
            };
            let start = value.iter().position(|&b| b != b' ').unwrap_or(value.len());
            actual_headers.insert(
                Key::from_bytes(name),
                Value::String(value[start..].to_vec().into()),
            );
        } else {
            actual_headers.insert(name.clone(), value.clone());
        }
    }
    expected_headers.iter().all(|(key, expected)| {
        actual_headers
            .get(key)
            .is_some_and(|actual| expected.identical(actual))
    })
}

/// `assertHttpClientRequest($expectedUrl, $expectedMethod, $expectedBody,
/// $expectedHeaders, $httpClientId)` on the profile `getProfile()` gave.
///
/// # Errors
///
/// The assertion's failure.
pub fn assert_http_client_request(
    profile: Option<&Value>,
    expected_url: &str,
    expected_method: &str,
    expected_body: &Value,
    expected_headers: &PhpArray,
    http_client_id: &str,
) -> Result<(), AssertionError> {
    let clients = clients(profile)?;
    let mut expected_request_has_been_found = false;
    let mut url_and_method_have_been_found = false;

    for trace in traces(&clients, http_client_id)? {
        if !is_request(&trace, expected_url, expected_method) {
            continue;
        }

        url_and_method_have_been_found = true;

        if !expected_body.is_null() && !body_matches(&trace, expected_body) {
            continue;
        }

        if !expected_headers.is_empty() && !headers_match(&trace, expected_headers) {
            continue;
        }

        expected_request_has_been_found = true;
        break;
    }

    if expected_request_has_been_found {
        return Ok(());
    }
    let message = if url_and_method_have_been_found {
        format!(
            "The request \"{expected_method}\" - \"{expected_url}\" has been called, but with a different body or different headers."
        )
    } else {
        format!(
            "The expected request has not been called: \"{expected_method}\" - \"{expected_url}\""
        )
    };
    Err(AssertionError::expectation_failed(format!(
        "{message}\nFailed asserting that false is true."
    )))
}

/// `assertNotHttpClientRequest($unexpectedUrl, $expectedMethod,
/// $httpClientId)` on the profile `getProfile()` gave.
///
/// # Errors
///
/// The assertion's failure.
pub fn assert_not_http_client_request(
    profile: Option<&Value>,
    unexpected_url: &str,
    expected_method: &str,
    http_client_id: &str,
) -> Result<(), AssertionError> {
    let clients = clients(profile)?;
    let unexpected_url_has_been_found = traces(&clients, http_client_id)?
        .iter()
        .any(|trace| is_request(trace, unexpected_url, expected_method));
    if unexpected_url_has_been_found {
        return Err(AssertionError::expectation_failed(format!(
            "Unexpected URL called: \"{expected_method}\" - \"{unexpected_url}\"\nFailed asserting that true is false."
        )));
    }
    Ok(())
}

/// `assertHttpClientRequestCount($count, $httpClientId)` on the profile
/// `getProfile()` gave.
///
/// # Errors
///
/// The assertion's failure.
pub fn assert_http_client_request_count(
    profile: Option<&Value>,
    count: usize,
    http_client_id: &str,
) -> Result<(), AssertionError> {
    let clients = clients(profile)?;
    let actual = clients
        .get(&Key::from(http_client_id))
        .and_then(Value::as_array)
        .and_then(|c| c.get(&Key::from("traces")))
        .and_then(Value::as_array)
        .map_or(0, PhpArray::len);
    if actual != count {
        return Err(AssertionError::expectation_failed(format!(
            "Failed asserting that actual size {actual} matches expected size {count}."
        )));
    }
    Ok(())
}
