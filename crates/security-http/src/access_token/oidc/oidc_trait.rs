//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcTrait.php:
//! the `OidcUser` of the claims, and the check of the endpoints a
//! discovery document advertises.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_security_core::Error;
use symfony_security_core::user::OidcUser;

/// `createUser($claims)`.
///
/// # Errors
///
/// What `OidcUser`'s constructor throws.
pub(crate) fn create_user(claims: &PhpArray) -> Result<OidcUser, Error> {
    OidcUser::from_claims(claims)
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

    let scheme = php2rs_compatibility_tools::value::url::parse_url(endpoint.as_bytes())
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
