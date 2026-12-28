//! The service definitions of `Resources/config/security_authenticator_oidc_login.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_oidc_login.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, service_locator,
};

const CLIENT_SECRET_BASIC: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretBasic";
const CLIENT_SECRET_JWT: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretJwt";
const CLIENT_SECRET_POST: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretPost";
const DPOP_PROOF_FACTORY: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\Dpop\\DpopProofFactory";
const JWK: &str = "Jose\\Component\\Core\\JWK";
const NO_CLIENT_AUTHENTICATION: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\NoClientAuthentication";
const OIDC_BACK_CHANNEL_LOGOUT: &str =
    "Symfony\\Component\\Security\\Http\\Oidc\\OidcBackChannelLogout";
const OIDC_BACK_CHANNEL_LOGOUT_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\OidcBackChannelLogoutListener";
const OIDC_CLIENT: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClient";
const OIDC_DISCOVERY: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcDiscovery";
const OIDC_ENDED_SESSIONS: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcEndedSessions";
const OIDC_END_SESSION_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\OidcEndSessionListener";
const OIDC_ID_TOKEN: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcIdToken";
const OIDC_LOGIN_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\OidcLoginAuthenticator";
const OIDC_LOGIN_BACK_CHANNEL_LOGOUT_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Controller\\OidcLoginBackChannelLogoutController";
const OIDC_LOGIN_START_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Controller\\OidcLoginStartController";
const OIDC_LOGOUT_TOKEN: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcLogoutToken";
const OIDC_SIGNATURE_VERIFIER: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcSignatureVerifier";
const OIDC_TOKEN_REFRESHER: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcTokenRefresher";
const OIDC_TOKEN_REFRESH_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\OidcTokenRefreshListener";
const PRIVATE_KEY_JWT: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\PrivateKeyJwt";
const SELF_SIGNED_TLS_CLIENT_AUTH: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\SelfSignedTlsClientAuth";
const TLS_CLIENT_AUTH: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\TlsClientAuth";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.authenticator.oidc_login"),
            Some(OIDC_LOGIN_AUTHENTICATOR),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.http_utils"),
            abstract_arg("user provider"),
            abstract_arg("OIDC client"),
            abstract_arg("OIDC discovery"),
            abstract_arg("ID token"),
            abstract_arg("client ID"),
            abstract_arg("authentication success handler"),
            abstract_arg("authentication failure handler"),
            abstract_arg("options"),
            abstract_arg("authorization params"),
            Value::Null,
            service("clock"),
            abstract_arg("firewall event dispatcher"),
            Value::Null
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.signature_verifier"),
            Some(OIDC_SIGNATURE_VERIFIER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("OIDC discovery"),
            service("cache.security.discovery"),
            service("http_client"),
            abstract_arg("signature algorithms"),
            abstract_arg("default JWKS cache TTL"),
            abstract_arg("enforce key usage verification"),
            service("clock")
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.id_token"),
            Some(OIDC_ID_TOKEN),
        )?
        .r#abstract(true)?
        .args(php_array![service("clock"), 0])?;
    services
        .set(
            Some("security.authenticator.oidc_login.discovery"),
            Some(OIDC_DISCOVERY),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("http_client"),
            service("cache.security.discovery"),
            ".well-known/openid-configuration",
            abstract_arg("issuer"),
            abstract_arg("cache TTL"),
            Value::Null,
            abstract_arg(concat!(
                "endpoints that must be announced and must not downgrade to ",
                "plain HTTP the transport of the discovery document"
            )),
            abstract_arg("endpoints whose mutual-TLS alias is checked the same way")
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.client"),
            Some(OIDC_CLIENT),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("http_client"),
            abstract_arg("OIDC discovery"),
            abstract_arg("client ID"),
            abstract_arg("client authentication"),
            abstract_arg("HTTP client options presenting the client certificate, or none"),
            Value::Null
        ])?;
    services.set(
        Some("security.oauth2.client_authentication.none"),
        Some(NO_CLIENT_AUTHENTICATION),
    )?;
    services
        .set(
            Some("security.oauth2.client_authentication.client_secret_basic"),
            Some(CLIENT_SECRET_BASIC),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("client secret")])?;
    services
        .set(
            Some("security.oauth2.client_authentication.client_secret_post"),
            Some(CLIENT_SECRET_POST),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("client secret")])?;
    services
        .set(
            Some("security.oauth2.client_authentication.client_secret_jwt"),
            Some(CLIENT_SECRET_JWT),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("client secret"),
            abstract_arg("signature algorithm"),
            abstract_arg("assertion lifetime"),
            service("clock"),
            abstract_arg("the discovery naming the audience, or null for the token endpoint")
        ])?;
    services
        .set(
            Some("security.oauth2.client_authentication.private_key_jwt"),
            Some(PRIVATE_KEY_JWT),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("client signing key"),
            abstract_arg("signature algorithm"),
            abstract_arg("assertion lifetime"),
            service("clock"),
            abstract_arg("the discovery naming the audience, or null for the token endpoint")
        ])?;
    services.set(
        Some("security.oauth2.client_authentication.tls_client_auth"),
        Some(TLS_CLIENT_AUTH),
    )?;
    services.set(
        Some("security.oauth2.client_authentication.self_signed_tls_client_auth"),
        Some(SELF_SIGNED_TLS_CLIENT_AUTH),
    )?;
    services
        .set(
            Some("security.oauth2.dpop.proof_factory"),
            Some(DPOP_PROOF_FACTORY),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("proof signing key"),
            abstract_arg("signature algorithm"),
            service("clock")
        ])?;
    services
        .set(Some("security.oauth2.dpop.signing_key"), Some(JWK))?
        .r#abstract(true)?
        .factory(php_array![JWK, "createFromJson"])?
        .args(php_array![abstract_arg("JSON-encoded JWK")])?;
    services
        .set(
            Some("security.oauth2.client_authentication.private_key_jwt.signing_key"),
            Some(JWK),
        )?
        .r#abstract(true)?
        .factory(php_array![JWK, "createFromJson"])?
        .args(php_array![abstract_arg("JSON-encoded JWK")])?;
    services
        .set(
            Some("security.authenticator.oidc_login.start_controller"),
            Some(OIDC_LOGIN_START_CONTROLLER),
        )?
        .public()?
        .args(php_array![service_locator(PhpArray::new())?])?;
    services
        .set(
            Some("security.authenticator.oidc_login.backchannel_logout_controller"),
            Some(OIDC_LOGIN_BACK_CHANNEL_LOGOUT_CONTROLLER),
        )?
        .public()?
        .args(php_array![service_locator(PhpArray::new())?])?;
    services
        .set(
            Some("security.authenticator.oidc_login.backchannel_logout"),
            Some(OIDC_BACK_CHANNEL_LOGOUT),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("signature verifier"),
            abstract_arg("logout token"),
            abstract_arg("OIDC discovery"),
            abstract_arg("client ID"),
            abstract_arg("ended sessions"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.oidc_login.logout_token"),
            Some(OIDC_LOGOUT_TOKEN),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("clock"),
            abstract_arg("allowed time drift")
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.ended_sessions"),
            Some(OIDC_ENDED_SESSIONS),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("cache pool"),
            abstract_arg("firewall name"),
            abstract_arg("lifetime")
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.backchannel_logout_listener"),
            Some(OIDC_BACK_CHANNEL_LOGOUT_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("ended sessions"),
            abstract_arg("firewall name")
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.token_refresher"),
            Some(OIDC_TOKEN_REFRESHER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("OIDC client"),
            abstract_arg("OIDC discovery"),
            abstract_arg("ID token"),
            abstract_arg("client ID"),
            Value::Null,
            abstract_arg("leeway"),
            service("clock"),
            abstract_arg("firewall name")
        ])?;
    services
        .set(
            Some("security.authenticator.oidc_login.token_refresh_listener"),
            Some(OIDC_TOKEN_REFRESH_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.token_storage"),
            abstract_arg("OIDC token refresher"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.oidc_login.end_session_listener"),
            Some(OIDC_END_SESSION_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("OIDC discovery"),
            service("security.http_utils"),
            abstract_arg("post-logout redirect path"),
            service("logger").null_on_invalid(),
            abstract_arg("firewall name")
        ])?;

    Ok(())
}
