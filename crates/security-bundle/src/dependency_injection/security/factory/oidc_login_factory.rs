//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\OidcLoginFactory.php:
//! the `oidc_login` firewall key, the `OpenID` Connect Authorization Code
//! Flow authentication.
//!
//! `ContainerBuilder::willBeAvailable()` looks the classes up in the
//! container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/OidcLoginFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};
use symfony_security_http::util::secure_url::is_secure_url;

use super::access_token_factory::add_parameter_entry;
use super::authenticator_factory_interface::Authenticators;
use super::{AbstractFactory, AuthenticatorFactoryInterface};
use crate::dependency_injection::security::access_token::oidc_token_handler_factory::{
    HTTP_CLIENT_INTERFACE, JOSE_ALGORITHM,
};
use crate::dependency_injection::security_extension::{get, load_service_file, ref_value, string};
use crate::php::isset;

/// `OidcClientInterface::class`.
const OIDC_CLIENT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClientInterface";
/// `CheckRefreshedUserEvent::class`.
const CHECK_REFRESHED_USER_EVENT: &str =
    "Symfony\\Component\\Security\\Http\\Event\\CheckRefreshedUserEvent";

/// The client authentication methods with nothing to configure.
const METHODS_WITHOUT_PARAMETER: [&str; 3] =
    ["none", "tls_client_auth", "self_signed_tls_client_auth"];

/// `$v[$key] ?? null`.
fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.as_array().map_or(&Value::Null, |v| get(v, key))
}

/// The check of `provider_uri`.
fn insecure_provider_uri(v: &Value) -> bool {
    // An environment variable is an empty string at this point, so it cannot
    // be checked here; OidcDiscovery checks the resolved value at runtime.
    // Declaring the node ->cannotBeEmpty() is what would make the Config
    // component reject environment variables outright, next to a validator.
    let v = string(v);
    !v.is_empty() && !is_secure_url(&v)
}

/// The check of `discovery_uri`.
fn insecure_discovery_uri(v: &Value) -> bool {
    let v = string(v);
    if v.is_empty() {
        return false;
    }

    let scheme = v.split_once("://").map(|(scheme, _)| scheme);
    !scheme.is_some_and(|scheme| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    }) || !is_secure_url(&v)
}

/// A bare string is the id of a service, except the methods taking no
/// parameter, which would otherwise have to be written as a service id or
/// as a single-key mapping.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a normalization closure returns a Result"
)]
fn client_authentication_shorthand(v: Value) -> Result<Value, ConfigError> {
    let name = string(&v);
    Ok(Value::Array(
        if METHODS_WITHOUT_PARAMETER.contains(&name.as_str()) {
            php_array![name => true]
        } else {
            php_array!["id" => v]
        },
    ))
}

/// The check of `authorization_params`: the authenticator manages these.
fn sets_managed_parameter(v: &Value) -> bool {
    [
        "response_type",
        "client_id",
        "redirect_uri",
        "scope",
        "state",
        "nonce",
        "code_challenge",
        "code_challenge_method",
        "max_age",
        "dpop_jkt",
    ]
    .iter()
    .any(|name| {
        v.as_array()
            .is_some_and(|v| v.contains_key(&Key::from(*name)))
    })
}

/// `isset($v['client_authentication']['none'])`: a public client.
fn is_public_client(v: &Value) -> bool {
    !field(field(v, "client_authentication"), "none").is_null()
}

/// Whether the two mutual-TLS methods miss the certificate they need.
fn misses_client_certificate(v: &Value) -> bool {
    let method = |name: &str| *field(field(v, "client_authentication"), name) == Value::Bool(true);
    field(v, "client_certificate").is_null()
        && (method("tls_client_auth") || method("self_signed_tls_client_auth"))
}

/// `createClientCertificateNode()`: the node of the certificate the
/// client presents to the provider.
///
/// It belongs to the client and not to its authentication method, since a
/// client may present one only to have its tokens bound to it (RFC 8705,
/// Section 4).
fn client_certificate_node<P: Clone>(node: &ArrayNodeDefinition<P>) -> Result<(), ConfigError> {
    node.info("The TLS client certificate presented to the token and UserInfo endpoints.")
        .example(Value::Array(php_array![
            "certificate" => "%kernel.project_dir%/config/oidc/client.pem",
            "key" => "%kernel.project_dir%/config/oidc/client.key",
        ]))?
        .before_normalization()
        .if_string()
        .then(|v| Ok(Value::Array(php_array!["certificate" => v])))
        .end()?
        .children()
        .scalar_node("certificate")?
        .is_required()?
        .cannot_be_empty()?
        .info("Path to the PEM file of the certificate.")
        .end()
        .scalar_node("key")?
        .default_null()?
        .cannot_be_empty()?
        .info("Path to the PEM file of the private key, when not in the certificate file.")
        .end()
        .scalar_node("passphrase")?
        .default_null()?
        .cannot_be_empty()?
        .info("Passphrase of the private key.")
        .end();
    Ok(())
}

/// What a client assertion names as its audience, or null for the endpoint
/// the request is made to.
///
/// The issuer is named by the discovery rather than by the configured
/// `provider_uri`, and so resolved when the assertion is signed rather
/// than while the container compiles: the two are compared ignoring a
/// trailing slash, and what a provider verifies an audience against is the
/// spelling it announces itself.
fn assertion_audience(config: &Value, discovery: &Value) -> Value {
    if string(field(config, "audience")) == "token_endpoint" {
        Value::Null
    } else {
        discovery.clone()
    }
}

/// `$definition->replaceArgument()` for each `(index, argument)`.
fn replace<const N: usize>(definition: &Definition, arguments: [(i64, Value); N]) -> Result<()> {
    for (index, argument) in arguments {
        definition.replace_argument(index, argument)?;
    }
    Ok(())
}

/// `$locator->setValues([$firewallName => $service] + $locator->getValues())`
/// of the service locator a controller is made with.
fn add_to_locator(
    container: &ContainerBuilder,
    controller: &str,
    firewall_name: &str,
    service: Value,
) -> Result<()> {
    let argument = container.get_definition(controller)?.argument(0)?;
    if let Some(locator) = ServiceLocatorArgument::from_value(&argument) {
        let mut values = PhpArray::new();
        values.insert(firewall_name, service);
        for (key, value) in locator.values().iter() {
            if !values.contains_key(key) {
                values.insert(key.clone(), value.clone());
            }
        }
        locator.set_values(values);
    }
    Ok(())
}

/// `class OidcLoginFactory extends AbstractFactory implements
/// FirewallListenerFactoryInterface`.
#[derive(Debug, Clone, Default)]
pub struct OidcLoginFactory {
    parent: AbstractFactory,
}

impl OidcLoginFactory {
    /// `OidcLoginFactory::PRIORITY`.
    pub const PRIORITY: i64 = -25;

    /// `new OidcLoginFactory()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `createClientAuthentication()`: registers the client authentication
    /// of the firewall and returns its service id.
    ///
    /// A method this bundle knows is built here, which is what lets the
    /// configuration check the rules a public client cannot bend; anything
    /// else is the service the `id` option names, whose method is only
    /// known once it is built.
    fn create_client_authentication(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        discovery: &Value,
    ) -> Result<String> {
        if isset(config, "id") {
            return Ok(string(get(config, "id")));
        }

        // the methods with nothing to configure, so every firewall using one shares its service
        for method in METHODS_WITHOUT_PARAMETER {
            if isset(config, method) {
                return Ok(format!("security.oauth2.client_authentication.{method}"));
            }
        }

        let (method, value) = config
            .iter()
            .next()
            .map_or_else(Default::default, |(key, value)| {
                (
                    String::from_utf8_lossy(&key.bytes()).into_owned(),
                    value.clone(),
                )
            });
        let definition =
            Definition::child(&format!("security.oauth2.client_authentication.{method}"));
        let secret = match method.as_str() {
            "client_secret_jwt" => Some(field(&value, "secret").clone()),
            "private_key_jwt" => {
                let key = Definition::child(
                    "security.oauth2.client_authentication.private_key_jwt.signing_key",
                );
                key.replace_argument(0, field(&value, "key").clone())?;
                Some(Value::from(key))
            }
            _ => None,
        };
        if let Some(secret) = secret {
            // index 3, the clock, is left to the abstract definition
            replace(
                &definition,
                [
                    (0, secret),
                    (1, field(&value, "algorithm").clone()),
                    (2, field(&value, "lifetime").clone()),
                    (4, assertion_audience(&value, discovery)),
                ],
            )?;
        } else {
            definition.replace_argument(0, value)?;
        }

        let client_authentication_id =
            format!("security.authenticator.oidc_login.client_authentication.{firewall_name}");
        container.set_definition(&client_authentication_id, definition)?;

        Ok(client_authentication_id)
    }

    /// The back-channel logout services of `createAuthenticator()`.
    fn create_backchannel_logout(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        signature_verifier: &Value,
        discovery: &Value,
    ) -> Result<()> {
        let logout = get(config, "backchannel_logout");
        let ended_sessions_id =
            format!("security.authenticator.oidc_login.ended_sessions.{firewall_name}");
        replace(
            &container.set_definition(
                &ended_sessions_id,
                Definition::child("security.authenticator.oidc_login.ended_sessions"),
            )?,
            [
                (0, ref_value(&string(field(logout, "cache")))),
                (1, Value::from(firewall_name)),
                (2, field(logout, "lifetime").clone()),
            ],
        )?;

        let logout_token_id =
            format!("security.authenticator.oidc_login.logout_token.{firewall_name}");
        container
            .set_definition(
                &logout_token_id,
                Definition::child("security.authenticator.oidc_login.logout_token"),
            )?
            .replace_argument(1, get(config, "allowed_time_drift").clone())?;

        let logout_id =
            format!("security.authenticator.oidc_login.backchannel_logout.{firewall_name}");
        replace(
            &container.set_definition(
                &logout_id,
                Definition::child("security.authenticator.oidc_login.backchannel_logout"),
            )?,
            [
                // never null: the configuration refuses the two options together
                (0, signature_verifier.clone()),
                (1, ref_value(&logout_token_id)),
                (2, discovery.clone()),
                (3, get(config, "client_id").clone()),
                (4, ref_value(&ended_sessions_id)),
            ],
        )?;

        let listener = container.set_definition(
            &format!(
                "security.authenticator.oidc_login.backchannel_logout_listener.{firewall_name}"
            ),
            Definition::child("security.authenticator.oidc_login.backchannel_logout_listener"),
        )?;
        listener.replace_argument(0, ref_value(&ended_sessions_id))?;
        listener.replace_argument(1, Value::from(firewall_name))?;
        // on the global dispatcher, and not on the one of this firewall:
        // RegisterGlobalSecurityEventListenersPass copies a global listener of
        // CheckRefreshedUserEvent onto every firewall dispatcher, which is what has the
        // login refused on a request to any firewall sharing the context it was made in
        listener.add_tag(
            "kernel.event_listener",
            php_array!["event" => CHECK_REFRESHED_USER_EVENT],
        );

        add_to_locator(
            container,
            "security.authenticator.oidc_login.backchannel_logout_controller",
            firewall_name,
            ref_value(&logout_id),
        )?;

        add_parameter_entry(
            container,
            "security.oidc_login.backchannel_logout_paths",
            firewall_name,
            Some(field(logout, "path").clone()),
        )
    }
}

impl AuthenticatorFactoryInterface for OidcLoginFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "oidc-login"
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(node)?;

        node.validate()
            .if_true_with(misses_client_certificate)
            .then_invalid("The OIDC \"tls_client_auth\" and \"self_signed_tls_client_auth\" methods require the \"client_certificate\" option.")
            .end()?;

        let builder = node.children()
.scalar_node("provider_uri")?
.is_required()?
.validate()
.if_true_with(insecure_provider_uri)
.then_invalid("The OIDC \"provider_uri\" must use HTTPS (got %s): the authorization code, the PKCE verifier and the tokens it is exchanged for are only confidential over TLS. Use HTTPS, or a loopback host (localhost, 127.0.0.1, ::1, *.localhost) for local development.")
.end()?
.info("The OIDC Issuer URL (e.g. \"https://accounts.example.com\"). Used for .well-known/openid-configuration discovery unless \"discovery_uri\" is set.")
.end()
.scalar_node("discovery_uri")?
.default_null()?
.validate()
.if_true_with(insecure_discovery_uri)
.then_invalid("The OIDC \"discovery_uri\" must use HTTPS (got %s): a discovery document read over plain HTTP can name any endpoint. Use HTTPS, or a loopback host (localhost, 127.0.0.1, ::1, *.localhost) for local development.")
.end()?
.info("Absolute URL of the discovery document. The \"issuer\" it announces is still checked against \"provider_uri\".")
.end()
.scalar_node("http_client")?
.resolves_at_compile_time(true)
.default_null()?
.cannot_be_empty()?
.info("The id of the HttpClient service every call to the provider is made with: discovery, JWKS, token and UserInfo endpoints. Defaults to \"http_client\". A scoped client must scope the discovery host and every host the provider announces.")
.end()
.scalar_node("client_id")?
.is_required()?
.cannot_be_empty()?
.info("The OIDC client identifier.")
.end();
        client_certificate_node(&builder.array_node("client_certificate", None)?)?;
        builder
            .array_node("client_authentication", None)?
.is_required()?
.info("How the client authenticates at the token endpoint, which RFC 7591, Section 2 names in its \"token_endpoint_auth_method\" metadata. Set the method Symfony ships with its parameters, or the id of a service implementing \"Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientAuthenticationInterface\" for a scheme it does not. Exactly one of them.")
.example(Value::Array(php_array!["client_secret_basic" => "%env(OIDC_CLIENT_SECRET)%"]))?
// a bare string is the id of a service, except "none", which is the one

// method taking no parameter and would otherwise have to be written as a

// service id or as a single-key mapping to declare a public client

.before_normalization()
.if_string()
.then(client_authentication_shorthand)
.end()?
// "isRequired" must be set otherwise the following custom validation is not called

.validate()
.if_true_with(|v| v.as_array().is_some_and(|a| a.len() != 1))
.then_invalid("Exactly one OIDC \"client_authentication\" method must be configured, got %s. Set \"client_secret_basic\", \"client_secret_post\", \"client_secret_jwt\", \"private_key_jwt\", \"tls_client_auth\", \"self_signed_tls_client_auth\" or \"none\", or the \"id\" of your own implementation.")
.end()?
.validate()
.if_true_with(|v| *field(v, "none") == Value::Bool(false))
.then_invalid("The OIDC \"client_authentication.none\" option only takes true, which declares a public client. Set \"client_secret_basic\" or \"client_secret_post\" with your client secret to authenticate the client instead.")
.end()?
.validate()
.if_true_with(|v| {
 *field(v, "tls_client_auth") == Value::Bool(false) || *field(v, "self_signed_tls_client_auth") == Value::Bool(false) })
.then_invalid("The OIDC \"client_authentication.tls_client_auth\" and \"client_authentication.self_signed_tls_client_auth\" options only take true; the certificate is set with \"client_certificate\".")
.end()?
.children()
.scalar_node("client_secret_basic")?
.cannot_be_empty()?
.info("Send the client secret as HTTP Basic credentials, the \"client_secret_basic\" method of RFC 6749, Section 2.3.1, which the RFC recommends. Takes the client secret.")
.end()
.scalar_node("client_secret_post")?
.cannot_be_empty()?
.info("Send the client secret in the body of the token request, the \"client_secret_post\" method of RFC 6749, Section 2.3.1. Takes the client secret. Use it for the providers that support nothing else.")
.end()
.boolean_node("none")?
.treat_null_like(Value::Bool(true))
.info("Declare a public client (a SPA, a mobile or a native application), which holds no secret and relies on PKCE to protect the code exchange. It can disable neither PKCE nor the ID token signature check.")
.end()
.array_node("client_secret_jwt", None)?
.info("Authenticate with a JWT assertion keyed with the client secret, the \"client_secret_jwt\" method of OIDC Core 1.0, Section 9. The secret keys an HMAC and is never sent, but the provider holds it too and could sign an assertion in the name of the client: prefer \"private_key_jwt\", which nobody but the client can sign. Takes the client secret, or a mapping to also set \"algorithm\" and \"lifetime\".")
.example(Value::Array(php_array!["secret" => "%env(OIDC_CLIENT_SECRET)%", "algorithm" => "HS256"]))?
.before_normalization()
.if_string()
.then(|v| Ok(Value::Array(php_array!["secret" => v])))
.end()?
.children()
.scalar_node("secret")?
.is_required()?
.cannot_be_empty()?
.info("The client secret, whose octets key the HMAC. It must be at least as long as the digest the algorithm produces, which RFC 7518, Section 3.2 requires and the algorithm itself checks: 32 bytes for \"HS256\", 48 for \"HS384\", 64 for \"HS512\".")
.end()
.enum_node("algorithm")?
.values(vec![Value::from("HS256"), Value::from("HS384"), Value::from("HS512")])?
.default_value(Value::from("HS256"))?
.info("The MAC algorithm the assertion is signed with, which must be one your provider announces in \"token_endpoint_auth_signing_alg_values_supported\".")
.end()
.integer_node("lifetime")?
.min(1)?
.default_value(Value::Int(60))?
.info("How long an assertion is valid, in seconds. It is built for one request and sent right away, so keep it short: it is the window a provider that does not track the \"jti\" would accept a captured assertion in.")
.end()
.enum_node("audience")?
.resolves_at_compile_time(true)
.values(vec![Value::from("issuer"), Value::from("token_endpoint")])?
.default_value(Value::from("issuer"))?
.info("The audience of the assertion: the issuer of the provider, or its token endpoint for a provider that refuses the issuer.")
.end()
.end()
.end()
.array_node("private_key_jwt", None)?
.info("Authenticate with a JWT assertion signed with the private key of the client, the \"private_key_jwt\" method of OIDC Core 1.0, Section 9, and the one FAPI 2.0 asks for. The provider only holds the public half, registered as the client \"jwks\" or fetched from its \"jwks_uri\", so it learns nothing it could authenticate as the client with.")
.example(Value::Array(php_array!["key" => "%env(OIDC_CLIENT_SIGNING_KEY)%", "algorithm" => "ES256"]))?
.before_normalization()
.if_string()
.then(|v| Ok(Value::Array(php_array!["key" => v])))
.end()?
.children()
.scalar_node("key")?
.is_required()?
.cannot_be_empty()?
.info("JSON-encoded JWK of the private key the assertion is signed with. Give it a \"kid\" when the client publishes several keys, so that the provider knows which one verifies the signature without trying them all.")
.end()
.enum_node("algorithm")?
.values(vec![Value::from("RS256"), Value::from("RS384"), Value::from("RS512"), Value::from("ES256"), Value::from("ES384"), Value::from("ES512"), Value::from("PS256"), Value::from("PS384"), Value::from("PS512")])?
.default_value(Value::from("RS256"))?
.info("The signature algorithm the assertion is signed with, which must be one your provider announces in \"token_endpoint_auth_signing_alg_values_supported\". FAPI 2.0 asks for \"PS256\" or \"ES256\".")
.end()
.integer_node("lifetime")?
.min(1)?
.default_value(Value::Int(60))?
.info("How long an assertion is valid, in seconds. It is built for one request and sent right away, so keep it short: it is the window a provider that does not track the \"jti\" would accept a captured assertion in.")
.end()
.enum_node("audience")?
.resolves_at_compile_time(true)
.values(vec![Value::from("issuer"), Value::from("token_endpoint")])?
.default_value(Value::from("issuer"))?
.info("The audience of the assertion: the issuer of the provider, or its token endpoint for a provider that refuses the issuer.")
.end()
.end()
.end()
.boolean_node("tls_client_auth")?
.treat_null_like(Value::Bool(true))
.info("Authenticate with \"client_certificate\", issued by a certificate authority.")
.end()
.boolean_node("self_signed_tls_client_auth")?
.treat_null_like(Value::Bool(true))
.info("Authenticate with \"client_certificate\", self-signed.")
.end()
.scalar_node("id")?
.resolves_at_compile_time(true)
.cannot_be_empty()?
.info("The id of a service implementing \"ClientAuthenticationInterface\", for a scheme Symfony does not ship. The method it reports is only known once it is built, so the rules a public client cannot bend are then checked when a login starts on this firewall instead of while the container compiles.")
.end()
.end()
.end()
.array_node("dpop", None)?
.info("Binds the tokens the provider issues to a key held by this client (DPoP); a token the provider did not bind is refused.")
.example(Value::Array(php_array!["key" => "%env(OIDC_DPOP_KEY)%", "algorithm" => "ES256"]))?
.before_normalization()
.if_string()
.then(|v| Ok(Value::Array(php_array!["key" => v])))
.end()?
.children()
.scalar_node("key")?
.is_required()?
.cannot_be_empty()?
.info("The private key the proofs are signed with, as a JSON-encoded JWK.")
.end()
.enum_node("algorithm")?
.values(vec![Value::from("ES256"), Value::from("ES384"), Value::from("ES512"), Value::from("PS256"), Value::from("PS384"), Value::from("PS512"), Value::from("RS256"), Value::from("RS384"), Value::from("RS512")])?
.default_value(Value::from("ES256"))?
.info("The algorithm the proofs are signed with, among the \"dpop_signing_alg_values_supported\" of the provider.")
.end()
.end()
.end()
.array_node("scope", None)?
.before_normalization()
.cast_to_array()
.end()?
.scalar_prototype()?
.end()
.default_value(Value::Array(php_array!["openid"]))?
.info("The scopes of the authorization request, as a list or as a space-separated string. \"openid\" is always requested, as OIDC requires it; add e.g. \"profile\" or \"email\" to get the matching claims from the UserInfo endpoint, and map them onto your own user with a user provider.")
.end()
.scalar_node("check_path")?
.resolves_at_compile_time(true)
.cannot_be_empty()?
.default_value(Value::from("/oidc/callback"))?
.info("The firewall path where the OIDC provider redirects after authentication. Must match a redirect URI registered with the provider. A route is declared for this path by the \"security.route_loader\" service, which the application must import. A route name is accepted too, in which case no route is declared for it.")
.end()
.scalar_node("start_path")?
.resolves_at_compile_time(true)
.cannot_be_empty()?
.default_value(Value::from("/oidc/start"))?
.info("The path where the route loader declares a route that starts the flow by redirecting to the provider; link to it e.g. from the login page of a firewall offering several ways to log in. A route name is accepted too, in which case no route is declared for it.")
.end()
.integer_node("discovery_cache_ttl")?
.default_value(Value::Int(3600))?
.min(0)?
.info("TTL in seconds for caching the OIDC discovery configuration, and for the provider JWKS when it advertises no cache lifetime itself.")
.end()
.integer_node("allowed_time_drift")?
.default_value(Value::Int(0))?
.min(0)?
.info("Allowed clock skew in seconds when validating ID token time claims.")
.end()
.enum_node("user_data_source")?
.resolves_at_compile_time(true)
.values(vec![Value::from("userinfo"), Value::from("id_token")])?
.default_value(Value::from("userinfo"))?
.info("Where the user claims are read from: \"userinfo\" (default) fetches them from the UserInfo endpoint; \"id_token\" reads them from the validated ID token instead, for providers that put the requested claims there, some of which expose no UserInfo endpoint at all, which is then not required to be announced.")
.end()
.scalar_node("user_identifier_claim")?
.default_value(Value::from("sub"))?
.info("The claim the user identifier is read from. \"sub\" (default) is the only claim OIDC guarantees stable and unique for the user. Only pick another claim, e.g. \"email\", when the provider guarantees its value unique, verified and stable too: whoever controls the value of that claim at the provider owns the matching account here.")
.end()
.array_node("id_token_signature", None)?
.add_defaults_if_not_set()
.children()
.boolean_node("required")?
.resolves_at_compile_time(true)
.default_true()?
.info("When true (default), the ID token signature is verified against the provider JWKS. Setting it to false decodes the ID token without verifying it, which OIDC Core 1.0, Section 3.1.3.7, item 6 only allows because the token comes from the token endpoint over TLS: it is then only as safe as the TLS verification of the HTTP client used for that request, so never turn it off with a client configured with \"verify_peer: false\" or \"verify_host: false\", nor behind a TLS-terminating proxy. A public client, whose \"client_authentication\" reports the \"none\" method, cannot turn it off at all.")
.end()
.array_node("algorithms", Some("algorithm"))?
.before_normalization()
.cast_to_array()
.end()?
.scalar_prototype()?
.end()
.default_value(Value::Array(php_array!["RS256"]))?
.requires_at_least_one_element()
.info("The signature algorithms the ID token is accepted to be signed with, among \"RS256\", \"RS384\", \"RS512\", \"ES256\", \"ES384\", \"ES512\", \"PS256\", \"PS384\" and \"PS512\". Defaults to \"RS256\", the only algorithm OIDC Core 1.0 requires providers to support; list the one your provider announces in \"id_token_signing_alg_values_supported\" when it signs with another. No HMAC algorithm is accepted, so that a public key can never be used as a shared secret.")
.end()
.boolean_node("enforce_key_usage_verification")?
.default_true()?
.info("When enabled (default), only keys explicitly designated for signature (via \"use\":\"sig\" or a \"key_ops\" entry containing \"sign\"/\"verify\") are accepted. When disabled, keys without any usage designation are also accepted; keys explicitly restricted to encryption are still rejected.")
.end()
.end()
.end()
.array_node("pkce", None)?
.add_defaults_if_not_set()
.children()
.boolean_node("enabled")?
.default_true()?
.info("Whether to use PKCE (Proof Key for Code Exchange, RFC 7636), which any current provider should support; only disable it for one that rejects the \"code_challenge\" parameter. A public client, whose \"client_authentication\" reports the \"none\" method, cannot disable it at all.")
.end()
.enum_node("method")?
.values(vec![Value::from("S256"), Value::from("plain")])?
.default_value(Value::from("S256"))?
.info("The PKCE code challenge method. RFC 7636, Section 4.2 mandates \"S256\" for every client able to compute it, so only ever pick \"plain\" for a provider that supports nothing else.")
.end()
.end()
.end()
.integer_node("max_age")?
.min(0)?
.info("Maximum elapsed seconds since the end-user authentication, sent as the \"max_age\" authorization parameter; the ID token must then carry an \"auth_time\" claim, which is checked against this value, \"allowed_time_drift\" included.")
.end()
.array_node("authorization_params", None)?
.normalize_keys(false)
.use_attribute_as_key("name", true)
.scalar_prototype()?
.end()
.default_value(Value::Array(PhpArray::new()))?
.info("Additional parameters of the authorization request (e.g. \"prompt\", \"display\", \"ui_locales\", \"acr_values\", \"login_hint\"). Listen to OidcAuthorizationRequestEvent to compute them per request.")
.validate()
.if_true_with(sets_managed_parameter)
.then_invalid("The OIDC \"authorization_params\" option cannot set \"response_type\", \"client_id\", \"redirect_uri\", \"scope\", \"state\", \"nonce\", \"code_challenge\", \"code_challenge_method\", \"max_age\" nor \"dpop_jkt\": the authenticator manages these; use the dedicated \"scope\", \"max_age\" and \"dpop\" options.")
.end()?
.end()
.array_node("refresh_access_token", None)?
.can_be_enabled(None)?
.info("Renew the access token with the refresh token grant of RFC 6749, Section 6, so that it stays usable to call an API on behalf of the logged-in user. The provider only issues a refresh token when it was asked for one, e.g. with the \"offline_access\" scope, and the renewal needs the \"expires_in\" it is optional for the provider to report. Whether this is enabled or not, the tokens are held as the \"oauth2_refresh_token\", \"oauth2_access_token\" and \"oauth2_access_token_expires_at\" attributes of the security token, and the \"security.authenticator.oidc_login.token_refresher.<firewall>\" service renews them on demand. A provider rotating refresh tokens expects the previous one never to be replayed, which a session handler locking the session guarantees, and the default one does.")
.children()
.integer_node("leeway")?
.default_value(Value::Int(30))?
.min(0)?
.info("How many seconds before its expiry the access token is renewed, so that one handed to a call in flight does not expire on the way.")
.end()
.end()
.end()
.boolean_node("enable_end_session")?
.resolves_at_compile_time(true)
.default_false()?
.info("Enable RP-Initiated Logout via the OIDC end_session_endpoint.")
.end()
.scalar_node("post_logout_redirect_path")?
.default_value(Value::from("/"))?
.info("Path or route to redirect to after OIDC logout.")
.end()
.array_node("backchannel_logout", None)?
.can_be_enabled(None)?
.info("Accept the logout tokens the OIDC provider posts when one of its sessions ends.")
.children()
.scalar_node("path")?
.resolves_at_compile_time(true)
.cannot_be_empty()?
.default_value(Value::from("/oidc/backchannel-logout"))?
.info("Path where the OIDC provider posts its logout tokens.")
.validate()
.if_true_with(|v| !string(v).starts_with('/'))
.then_invalid("The OIDC \"backchannel_logout.path\" option must be a path starting with \"/\".")
.end()?
.end()
.scalar_node("cache")?
.resolves_at_compile_time(true)
.cannot_be_empty()?
.default_value(Value::from("cache.security"))?
.info("Id of the cache pool remembering the ended provider sessions, shared by every server of the application.")
.end()
.integer_node("lifetime")?
.min(1)?
.default_value(Value::Int(86400))?
.info("How long an ended provider session is remembered, in seconds; at least how long a session can stay idle.")
.end()
.end()
.end();

        // the two rules a public client cannot bend, checked here for the methods this
        // bundle builds itself, so that a faulty configuration names the firewall it is
        // in and a key that can be grepped for; a "client_authentication.id" only reports
        // its method once built, so the same two rules are checked again by the
        // constructor of OidcLoginAuthenticator, which is what catches that case
        let signature_required =
            |v: &Value| field(field(v, "id_token_signature"), "required").is_truthy();
        node.validate()
            .if_true_with(move |v| {
                field(field(v, "backchannel_logout"), "enabled").is_truthy()
                    && !signature_required(v)
            })
            .then_invalid("The OIDC \"backchannel_logout\" option cannot be enabled while \"id_token_signature.required\" is false: a logout token arrives from whoever reaches the endpoint, with no token endpoint request and no TLS verification behind it, so its signature is the only thing making it the provider's.")
            .end()?
            .validate()
            .if_true_with(|v| {
                is_public_client(v) && !field(field(v, "pkce"), "enabled").is_truthy()
            })
            .then_invalid("The OIDC \"pkce.enabled\" option cannot be false for a public client, declared by \"client_authentication.none\": a public client sends no secret, so PKCE is the only thing binding the authorization code to it.")
            .end()?
            .validate()
            .if_true_with(move |v| is_public_client(v) && !signature_required(v))
            .then_invalid("The OIDC \"id_token_signature.required\" option cannot be false for a public client, declared by \"client_authentication.none\": without the signature check, only the TLS verification of the token request ties the ID token to the provider, which is too little for a public client that has nothing but PKCE protecting its code exchange. Keep the check enabled, or authenticate the client with \"client_authentication.client_secret_basic\" or \"client_authentication.client_secret_post\".")
            .end()?;
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        if !container.will_be_available(
            "symfony/http-client",
            HTTP_CLIENT_INTERFACE,
            &["symfony/security-bundle"],
        ) {
            return Err(Error::logic(
                "You cannot use the \"oidc-login\" authenticator since the HttpClient component is not installed. Try running \"composer require symfony/http-client\".",
            ));
        }

        if !container.will_be_available(
            "web-token/jwt-library",
            JOSE_ALGORITHM,
            &["symfony/security-bundle"],
        ) {
            return Err(Error::logic(
                "You cannot use the \"oidc-login\" authenticator since \"web-token/jwt-library\" is not installed. Try running \"composer require web-token/jwt-library\".",
            ));
        }

        if !container.has_definition("security.authenticator.oidc_login") {
            load_service_file(container, "security_authenticator_oidc_login.php")?;
        }

        // these endpoints must be announced and must not downgrade to plain HTTP the
        // transport of the discovery document; the UserInfo endpoint is only required
        // when it is the source of the user claims, as a provider putting them in the
        // ID token does not necessarily expose one
        let user_info = string(get(config, "user_data_source")) == "userinfo";
        let mut checked_endpoints = vec!["authorization_endpoint", "token_endpoint"];
        if user_info {
            checked_endpoints.push("userinfo_endpoint");
        }

        // only the aliases this client requests with its certificate: the browser reaches the authorization endpoint
        let client_certificate = get(config, "client_certificate");
        let mut checked_mtls_aliases = Vec::new();
        if !client_certificate.is_null() {
            checked_mtls_aliases.push("token_endpoint");
            if user_info {
                checked_mtls_aliases.push("userinfo_endpoint");
            }
        }
        let strings =
            |names: Vec<&str>| Value::Array(PhpArray::list(names.into_iter().map(Value::from)));

        let http_client = match get(config, "http_client") {
            Value::Null => ref_value("http_client"),
            id => ref_value(&string(id)),
        };

        let discovery_id = format!("security.authenticator.oidc_login.discovery.{firewall_name}");
        let discovery_definition = container.set_definition(
            &discovery_id,
            Definition::child("security.authenticator.oidc_login.discovery"),
        )?;
        discovery_definition.set_lazy(true);
        replace(
            &discovery_definition,
            [
                (0, http_client.clone()),
                // the discovery URL is built from the issuer by OidcDiscovery, which is the only
                // place a "provider_uri" coming from an environment variable can be normalized
                (3, get(config, "provider_uri").clone()),
                (4, get(config, "discovery_cache_ttl").clone()),
                (6, strings(checked_endpoints)),
                (7, strings(checked_mtls_aliases)),
            ],
        )?;
        discovery_definition.add_tag("kernel.reset", php_array!["method" => "reset"]);

        let discovery_uri = get(config, "discovery_uri");
        if !discovery_uri.is_null() {
            discovery_definition.replace_argument(2, discovery_uri.clone())?;
        }
        let discovery = ref_value(&discovery_id);

        let id_token_id = format!("security.authenticator.oidc_login.id_token.{firewall_name}");
        container
            .set_definition(
                &id_token_id,
                Definition::child("security.authenticator.oidc_login.id_token"),
            )?
            .replace_argument(1, get(config, "allowed_time_drift").clone())?;

        // sent with each request of OidcClient rather than set on the HTTP client, so that it wins over the options of a scoped client and stays off the discovery and JWKS requests
        let certificate_options = if client_certificate.is_null() {
            PhpArray::new()
        } else {
            // null values too, so that the certificate is never paired with a key the HTTP client carries for another one
            php_array![
                "local_cert" => field(client_certificate, "certificate").clone(),
                "local_pk" => field(client_certificate, "key").clone(),
                "passphrase" => field(client_certificate, "passphrase").clone(),
            ]
        };

        let dpop_proof_factory = if isset(config, "dpop") {
            let dpop = get(config, "dpop");
            let dpop_proof_factory_id =
                format!("security.authenticator.oidc_login.dpop.{firewall_name}");
            let signing_key = Definition::child("security.oauth2.dpop.signing_key");
            signing_key.replace_argument(0, field(dpop, "key").clone())?;
            let factory = container.set_definition(
                &dpop_proof_factory_id,
                Definition::child("security.oauth2.dpop.proof_factory"),
            )?;
            factory.replace_argument(0, signing_key)?;
            factory.replace_argument(1, field(dpop, "algorithm").clone())?;
            ref_value(&dpop_proof_factory_id)
        } else {
            Value::Null
        };

        let oidc_client_id = format!("security.authenticator.oidc_login.client.{firewall_name}");
        let oidc_client = container.set_definition(
            &oidc_client_id,
            Definition::child("security.authenticator.oidc_login.client"),
        )?;
        oidc_client.set_lazy(true);
        let client_authentication = get(config, "client_authentication")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let client_authentication_id = Self::create_client_authentication(
            container,
            firewall_name,
            &client_authentication,
            &discovery,
        )?;
        replace(
            &oidc_client,
            [
                (0, http_client.clone()),
                (1, discovery.clone()),
                (2, get(config, "client_id").clone()),
                (3, ref_value(&client_authentication_id)),
                (4, Value::Array(certificate_options)),
                (5, dpop_proof_factory.clone()),
            ],
        )?;
        container.register_alias_for_argument(
            &oidc_client_id,
            OIDC_CLIENT_INTERFACE,
            Some(&format!("{firewall_name}.oidc_client")),
            Some(firewall_name),
        )?;

        let id_token_signature = get(config, "id_token_signature");
        let signature_verifier = if field(id_token_signature, "required").is_truthy() {
            let signature_verifier_id =
                format!("security.authenticator.oidc_login.signature_verifier.{firewall_name}");
            let verifier = container.set_definition(
                &signature_verifier_id,
                Definition::child("security.authenticator.oidc_login.signature_verifier"),
            )?;
            verifier.set_lazy(true);
            replace(
                &verifier,
                [
                    (0, discovery.clone()),
                    (2, http_client),
                    (3, field(id_token_signature, "algorithms").clone()),
                    (4, get(config, "discovery_cache_ttl").clone()),
                    (
                        5,
                        field(id_token_signature, "enforce_key_usage_verification").clone(),
                    ),
                ],
            )?;
            ref_value(&signature_verifier_id)
        } else {
            Value::Null
        };

        replace(
            &container.set_definition(
                &format!("security.authenticator.oidc_login.token_refresher.{firewall_name}"),
                Definition::child("security.authenticator.oidc_login.token_refresher"),
            )?,
            [
                (0, ref_value(&oidc_client_id)),
                (1, discovery.clone()),
                (2, ref_value(&id_token_id)),
                (3, get(config, "client_id").clone()),
                (4, signature_verifier.clone()),
                (
                    5,
                    field(get(config, "refresh_access_token"), "leeway").clone(),
                ),
                (7, Value::from(firewall_name)),
            ],
        )?;

        let authenticator_id = format!("security.authenticator.oidc_login.{firewall_name}");
        let mut options = PhpArray::new();
        for (key, value) in config.iter() {
            if self.parent.options().contains_key(key) {
                options.insert(key.clone(), value.clone());
            }
        }
        options.insert("firewall_name", Value::from(firewall_name));
        for name in ["scope", "user_data_source", "user_identifier_claim"] {
            options.insert(name, get(config, name).clone());
        }
        let pkce = get(config, "pkce");
        options.insert("pkce_enabled", field(pkce, "enabled").clone());
        options.insert("pkce_method", field(pkce, "method").clone());
        if isset(config, "max_age") {
            options.insert("max_age", get(config, "max_age").clone());
        }

        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.oidc_login"),
        )?;
        let key = self.get_key();
        let success_handler = self.parent.create_authentication_success_handler(
            key,
            container,
            firewall_name,
            config,
        )?;
        let failure_handler = self.parent.create_authentication_failure_handler(
            key,
            container,
            firewall_name,
            config,
        )?;
        let event_dispatcher = format!("security.event_dispatcher.{firewall_name}");
        replace(
            &authenticator,
            [
                (1, ref_value(user_provider_id.unwrap_or_default())),
                (2, ref_value(&oidc_client_id)),
                (3, discovery.clone()),
                (4, ref_value(&id_token_id)),
                (5, get(config, "client_id").clone()),
                (6, ref_value(&success_handler)),
                (7, ref_value(&failure_handler)),
                (8, Value::Array(options)),
                (9, get(config, "authorization_params").clone()),
                (10, signature_verifier.clone()),
                (12, ref_value(&event_dispatcher)),
                (13, dpop_proof_factory),
            ],
        )?;

        if get(config, "enable_end_session").is_truthy() {
            let listener = container.set_definition(
                &format!("security.authenticator.oidc_login.end_session_listener.{firewall_name}"),
                Definition::child("security.authenticator.oidc_login.end_session_listener"),
            )?;
            replace(
                &listener,
                [
                    (0, discovery.clone()),
                    (2, get(config, "post_logout_redirect_path").clone()),
                    (4, Value::from(firewall_name)),
                ],
            )?;
            listener.add_tag(
                "kernel.event_subscriber",
                php_array!["dispatcher" => event_dispatcher],
            );
        }

        if field(get(config, "backchannel_logout"), "enabled").is_truthy() {
            Self::create_backchannel_logout(
                container,
                firewall_name,
                config,
                &signature_verifier,
                &discovery,
            )?;
        }

        // a "check_path" holding a route name instead of a path gets no route declared
        // for it; the parameter is always set, as the route loader is wired on it
        for (parameter, option) in [
            ("security.oidc_login.callback_uris", "check_path"),
            ("security.oidc_login.start_paths", "start_path"),
        ] {
            let path = get(config, option);
            add_parameter_entry(
                container,
                parameter,
                firewall_name,
                string(path).starts_with('/').then(|| path.clone()),
            )?;
        }

        add_to_locator(
            container,
            "security.authenticator.oidc_login.start_controller",
            firewall_name,
            ref_value(&authenticator_id),
        )?;

        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }

    fn create_listeners(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
    ) -> Option<Result<Vec<String>>> {
        if !field(get(config, "refresh_access_token"), "enabled").is_truthy() {
            return Some(Ok(Vec::new()));
        }

        // the listener runs once the firewall restored the security token from the
        // session, so the renewed tokens are the ones this request and the rest of the
        // session see
        let listener_id =
            format!("security.authenticator.oidc_login.token_refresh_listener.{firewall_name}");
        let refresher =
            format!("security.authenticator.oidc_login.token_refresher.{firewall_name}");
        Some(
            container
                .set_definition(
                    &listener_id,
                    Definition::child("security.authenticator.oidc_login.token_refresh_listener"),
                )
                .and_then(|listener| {
                    listener.replace_argument(1, ref_value(&refresher))?;
                    Ok(vec![listener_id])
                }),
        )
    }
}
