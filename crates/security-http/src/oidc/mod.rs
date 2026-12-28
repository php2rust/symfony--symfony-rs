//! Oidc/: the discovery of an `OpenID` Connect provider, and its back-channel
//! logout.
//!
//! Upstream: none

use std::sync::Arc;

use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

pub mod oidc_back_channel_logout;
pub mod oidc_discovery;
pub mod oidc_ended_sessions;
pub mod oidc_logout_token;

pub use oidc_back_channel_logout::OidcBackChannelLogout;
pub use oidc_discovery::{OidcDiscovery, OidcDiscoveryOptions};
pub use oidc_ended_sessions::OidcEndedSessions;
pub use oidc_logout_token::OidcLogoutToken;

/// `$clock?->now()->getTimestamp() ?? time()`.
pub(crate) fn now(clock: Option<&Arc<dyn PsrClockInterface>>) -> i64 {
    clock.map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
        clock.now().get_timestamp()
    })
}

/// `new AuthenticationException($message)`.
pub(crate) fn authentication(message: impl Into<String>) -> Error {
    Error::new(Class::Authentication, message)
}

/// `new \InvalidArgumentException($message)`.
pub(crate) fn invalid_argument(message: impl Into<String>) -> Error {
    Error::php("InvalidArgumentException", message)
}

/// `new \LogicException($message)`.
pub(crate) fn logic(message: impl Into<String>) -> Error {
    Error::php("LogicException", message)
}

/// `$e instanceof HttpClientExceptionInterface`.
pub(crate) fn is_client_error(error: &Error) -> bool {
    matches!(&error.class, Class::Php(thrown) if thrown.class.contains("\\HttpClient\\"))
}

/// `hash('xxh128', $data)`.
pub(crate) fn xxh128(data: &[u8]) -> String {
    format!("{:032x}", twox_hash::XxHash3_128::oneshot(data))
}

/// `random_bytes($length)`.
pub(crate) fn random_bytes(length: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|_| {
        Error::php(
            "Random\\RandomException",
            "Could not gather sufficient random data",
        )
    })?;

    Ok(bytes)
}

/// `bin2hex($bytes)`.
pub(crate) fn bin2hex(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::bin2hex(bytes)).into_owned()
}

/// `$url.(str_contains($url, '?') ? '&' : '?').http_build_query($params, '',
/// '&', PHP_QUERY_RFC3986)`.
pub(crate) fn with_query(
    url: &str,
    params: &php2rs_compatibility_tools::value::PhpArray,
) -> String {
    let query = php2rs_compatibility_tools::value::url::http_build_query_with(
        params,
        b"&",
        php2rs_compatibility_tools::value::url::QueryEncoding::Rfc3986,
    )
    .unwrap_or_default();
    format!(
        "{url}{}{}",
        if url.contains('?') { '&' } else { '?' },
        String::from_utf8_lossy(&query)
    )
}
