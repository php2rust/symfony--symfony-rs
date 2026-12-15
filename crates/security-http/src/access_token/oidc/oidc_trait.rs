//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcTrait.php:
//! the `OidcUser` of the claims, and the check of the endpoints a
//! discovery document advertises.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcTrait.php

use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::filter::{FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, filter_var};
use php_value::{Key, PhpArray, Value};
use symfony_security_core::Error;
use symfony_security_core::user::OidcUser;
use symfony_string::{AbstractString, u};

/// `createUser($claims)`: the claims with camel-cased names (empty ones
/// dropped), `updatedAt` as a date, and only recognizable booleans for the
/// verified flags, as `new OidcUser(...$claims)`.
///
/// # Errors
///
/// What `OidcUser`'s constructor or `setTimestamp()` throws.
pub(crate) fn create_user(claims: &PhpArray) -> Result<OidcUser, Error> {
    let mut camel = PhpArray::new();
    for (name, value) in claims.iter() {
        if matches!(value, Value::Null) || matches!(value, Value::String(s) if s.is_empty()) {
            continue;
        }
        let name = match name {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let name = u(&name)
            .camel()
            .map_err(|e| Error::php("InvalidArgumentException", e.to_string()))?;
        camel.insert(name.as_str(), value.clone());
    }

    if let Some(updated_at) = camel.get(&Key::from("updatedAt")).cloned() {
        let timestamp = set_timestamp_argument(&updated_at)?;
        let date = DateTimeImmutable::from_timestamp(timestamp, 0, date_default_timezone_get());
        camel.insert("updatedAt", date.object());
    }

    // a string "false" would cast to true, so only a recognizable boolean
    // is kept, and any other value is dropped rather than turned into a
    // verified flag
    for flag in ["emailVerified", "phoneNumberVerified"] {
        let Some(value) = camel.get(&Key::from(flag)).cloned() else {
            continue;
        };
        let filtered = filter_var(
            &value,
            FILTER_VALIDATE_BOOL,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        )
        .map_err(|e| Error::php("ValueError", e.to_string()))?;
        if matches!(filtered, Value::Null) {
            camel.remove(&Key::from(flag));
        } else {
            camel.insert(flag, filtered);
        }
    }

    OidcUser::new(&camel)
}

/// The `int $timestamp` of `setTimestamp()`, coerced as PHP's
/// non-strict mode does.
pub(crate) fn set_timestamp_argument(value: &Value) -> Result<i64, Error> {
    match value {
        Value::Int(i) => Ok(*i),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP's int parameter coercion of an integral float"
        )]
        Value::Float(f) if f.fract() == 0.0 => Ok(*f as i64),
        Value::String(s) if s.to_string_lossy().trim().parse::<i64>().is_ok() => Ok(s
            .to_string_lossy()
            .trim()
            .parse::<i64>()
            .unwrap_or_default()),
        other => Err(Error::php(
            "TypeError",
            format!(
                "DateTimeImmutable::setTimestamp(): Argument #1 ($timestamp) must be of type int, {} given",
                other.debug_type()
            ),
        )),
    }
}

/// `checkDiscoveredEndpoint($endpoint, $key, $discoveryUrl)`: the
/// endpoint, which must not downgrade the `https` transport of the
/// discovery document.
///
/// # Errors
///
/// `\RuntimeException` for a missing endpoint or one that is not `https`
/// when the document came over `https`.
pub(crate) fn check_discovered_endpoint(
    endpoint: Option<&Value>,
    key: &str,
    discovery_url: Option<&str>,
) -> Result<String, Error> {
    let Some(Value::String(endpoint)) =
        endpoint.filter(|e| !matches!(e, Value::String(s) if s.is_empty()))
    else {
        return Err(Error::php(
            "RuntimeException",
            format!("The \"{key}\" is missing from the OIDC discovery document."),
        ));
    };

    let scheme = php_value::url::parse_url(endpoint.as_bytes())
        .and_then(|url| url.scheme)
        .filter(|scheme| !scheme.is_empty() && scheme != b"0");

    if let Some(scheme) = scheme
        && !scheme.eq_ignore_ascii_case(b"https")
        && discovery_url.unwrap_or_default().starts_with("https://")
    {
        return Err(Error::php(
            "RuntimeException",
            format!(
                "The \"{key}\" found in the OIDC discovery document must use the \"https\" scheme, \"{}\" given.",
                String::from_utf8_lossy(&scheme)
            ),
        ));
    }

    Ok(endpoint.to_string_lossy().into_owned())
}
