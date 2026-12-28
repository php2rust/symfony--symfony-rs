//! The `WWW-Authenticate` header that `AccessTokenAuthenticator` and
//! `InsufficientScopeAccessDeniedHandler` build alike.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::exception::Error;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

/// The `resource_metadata` of a challenge: a path is resolved against the
/// request.
pub(crate) fn resource_metadata(
    request: &RequestHandle,
    uri: Option<&str>,
) -> Result<Option<PhpString>, Error> {
    match uri {
        Some(uri) if uri.starts_with('/') => request
            .with_mut(|r: &mut Request| r.get_uri_for_path(uri.as_bytes()))
            .map(Some),
        uri => Ok(uri.map(PhpString::from)),
    }
}

/// `$scheme.' '.implode(',', $values)` of the parameters that are neither
/// `null` nor empty; the scheme alone when none is left. `parameters`
/// replace those of `data`.
pub(crate) fn challenge_header(
    scheme: &str,
    data: &[(&str, Option<PhpString>)],
    parameters: &PhpArray,
) -> PhpString {
    let mut all = PhpArray::new();
    for (name, value) in data {
        all.insert(
            Key::from(*name),
            value.clone().map_or(Value::Null, Value::String),
        );
    }
    for (name, value) in parameters {
        all.insert(name.clone(), value.clone());
    }

    let mut header = scheme.as_bytes().to_vec();
    let mut separator = b' ';
    for (name, value) in &all {
        let value = value.to_php_string().unwrap_or_default();
        if value.as_bytes().is_empty() {
            continue;
        }
        header.push(separator);
        separator = b',';
        header.extend_from_slice(&name.bytes());
        header.extend_from_slice(b"=\"");
        header.extend_from_slice(value.as_bytes());
        header.push(b'"');
    }

    PhpString::from(header)
}
