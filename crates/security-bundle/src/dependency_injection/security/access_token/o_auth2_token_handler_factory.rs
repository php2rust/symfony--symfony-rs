//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\OAuth2TokenHandlerFactory.php:
//! `token_handler.oauth2`, the `OAuth2` token introspection handler.
//!
//! Where the authorization server lives and how this resource server
//! authenticates there is the business of the HTTP client the
//! `http_client` option names, not of the firewall: a scoped client
//! declares the introspection endpoint as its `base_uri` and the
//! credentials RFC 7662 §2.1 requires the endpoint to demand as its
//! `auth_basic`. Those credentials are sent as given, where the
//! `client_secret_basic` of RFC 6749 §2.3.1 form-urlencodes both halves,
//! so a client id or a secret holding a colon, a plus, a space or a
//! non-ASCII byte must be encoded before it is passed. What is configured
//! here is only what the firewall itself needs, namely what the response
//! is confronted with.
//!
//! The `JWKSet` and the algorithm manager the `response_signature` option
//! builds are the ones of the `oidc` token handler: neither is tied to
//! `OpenID` Connect.
//!
//! `ContainerBuilder::willBeAvailable()` looks the classes up in the
//! container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/OAuth2TokenHandlerFactory.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

use super::oidc_token_handler_factory::{JOSE_ALGORITHM, audience};
use super::oidc_user_info_token_handler_factory::CACHE_INTERFACE;
use super::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};
use crate::dependency_injection::security_extension::{get, ref_value, string};
use crate::php::isset;

/// `class OAuth2TokenHandlerFactory implements TokenHandlerFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OAuth2TokenHandlerFactory;

/// `$config[$key]` as an array.
fn section(config: &PhpArray, key: &str) -> PhpArray {
    get(config, key).as_array().cloned().unwrap_or_default()
}

/// `$v['enabled']`, `$v['discovery']['enabled']`.
fn enabled(config: &PhpArray) -> bool {
    get(config, "enabled").is_truthy()
}

/// `array $v`.
fn array(v: &Value) -> PhpArray {
    v.as_array().cloned().unwrap_or_default()
}

impl TokenHandlerFactoryInterface for OAuth2TokenHandlerFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &Value) -> Result<()> {
        let config = config.as_array().cloned().unwrap_or_default();

        let token_handler_definition = container.set_definition(
            id,
            Definition::child("security.access_token_handler.oauth2"),
        )?;
        token_handler_definition.set_lazy(true);
        token_handler_definition.replace_argument(2, audience(&config))?;
        token_handler_definition.replace_argument(3, get(&config, "issuer").clone())?;
        token_handler_definition.replace_argument(4, get(&config, "claim").clone())?;
        token_handler_definition.replace_argument(6, get(&config, "allowed_time_drift").clone())?;

        if isset(&config, "http_client") {
            token_handler_definition
                .replace_argument(0, ref_value(&string(get(&config, "http_client"))))?;
        }

        if isset(&config, "cache") {
            if !container.will_be_available(
                "symfony/cache",
                CACHE_INTERFACE,
                &["symfony/security-bundle"],
            ) {
                return Err(Error::logic(
                    "You cannot cache the introspection responses of the \"oauth2\" token handler since the Cache component is not installed. Try running \"composer require symfony/cache\".",
                ));
            }

            let cache = section(&config, "cache");
            token_handler_definition.add_method_call(
                "enableCache",
                php_array![
                    ref_value(&string(get(&cache, "id"))),
                    format!("{id}.introspection."),
                    get(&cache, "ttl").clone(),
                ],
                false,
            )?;
        }

        let response_signature = section(&config, "response_signature");
        if enabled(&response_signature) {
            if !container.will_be_available(
                "web-token/jwt-library",
                JOSE_ALGORITHM,
                &["symfony/security-bundle"],
            ) {
                return Err(Error::logic(
                    "You cannot verify the signature of the introspection responses since \"web-token/jwt-library\" is not installed. Try running \"composer require web-token/jwt-library\".",
                ));
            }

            let signature = Definition::child("security.access_token_handler.oidc.signature");
            signature.replace_argument(0, get(&response_signature, "algorithms").clone())?;
            let keyset = get(&response_signature, "keyset");
            let keyset = if keyset.is_truthy() {
                let jwkset = Definition::child("security.access_token_handler.oidc.jwkset");
                jwkset.replace_argument(0, keyset.clone())?;
                Value::from(jwkset)
            } else {
                Value::Null
            };
            token_handler_definition.add_method_call(
                "enableSignedResponse",
                php_array![
                    signature,
                    keyset,
                    get(&response_signature, "enforce").clone()
                ],
                false,
            )?;

            let discovery = section(&response_signature, "discovery");
            if enabled(&discovery) {
                let client =
                    Definition::child("security.access_token_handler.oidc_discovery.http_client");
                client.replace_argument(0, Value::Array(PhpArray::new()))?;
                token_handler_definition.add_method_call(
                    "enableSignedResponseDiscovery",
                    php_array![
                        ref_value(&string(get(&section(&discovery, "cache"), "id"))),
                        client,
                        format!("{id}.authorization_server_metadata"),
                    ],
                    false,
                )?;

                token_handler_definition.add_tag(
                    "kernel.reset",
                    php_array!["method" => "reset", "on_invalid" => "ignore"],
                );
            }
        }
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "oauth2"
    }

    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        let oauth2 = node.array_node(self.get_key(), None)?;
        oauth2
            .before_normalization()
            .if_string()
            .then(|v| Ok(Value::Array(php_array!["http_client" => v])))
            .end()?;
        oauth2
            .validate()
            .if_true_with(|v| {
                let v = array(v);
                enabled(&section(&v, "response_signature")) && get(&v, "issuer").is_null()
            })
            .then_invalid("The \"issuer\" and \"audience\" options of the \"oauth2\" token handler are required when \"response_signature\" is enabled: RFC 9701 §5 makes \"iss\" and \"aud\" mandatory claims of the response.")
            .end()?;
        let children = oauth2.children();
        children
            .scalar_node("http_client")?
            .resolves_at_compile_time(true)
            .info("HttpClient service id the introspection endpoint is called with. Declare it as a scoped client whose \"base_uri\" is the introspection endpoint of your authorization server and whose \"auth_basic\" holds the credentials it authenticates with. Those are sent as given, where the \"client_secret_basic\" of RFC 6749 §2.3.1 form-urlencodes both halves, so encode a client id or a secret holding a colon, a plus or a space yourself.")
            .cannot_be_empty()?;
        children
            .array_node("audience", None)?
            .info("Identifiers of this resource server, one of which the \"aud\" of the introspection response must name. A single identifier may be given as a string. Defaults to the \"resource\" of \"resource_metadata\" when it is a URL.")
            .accept_and_wrap(&[ExprType::String], None)?
            .scalar_prototype()?
            .cannot_be_empty()?;
        children
            .scalar_node("issuer")?
            .info("Identifier of the authorization server, checked against the \"iss\" of the introspection response.")
            .default_null()?
            .cannot_be_empty()?;
        children
            .scalar_node("claim")?
            .info("Claim which contains the user identifier (e.g.: sub, username, email...). Defaults to \"sub\", falling back to \"username\".")
            .default_null()?
            .cannot_be_empty()?;
        children
            .integer_node("allowed_time_drift")?
            .info("Allowed time drift in seconds when validating the \"iat\", \"nbf\" and \"exp\" of the introspection response.")
            .default_value(Value::Int(0))?
            .min(0)?;
        let cache = children
            .array_node("cache", None)?
            .info("Cache the introspection responses of active tokens, never beyond their \"exp\".")
            .children();
        cache
            .scalar_node("id")?
            .resolves_at_compile_time(true)
            .info("Cache service id to use to cache the introspection responses.")
            .is_required()?
            .cannot_be_empty()?;
        cache
            .integer_node("ttl")?
            .info("Maximum lifetime in seconds of a cached introspection response. The shorter it is, the sooner a revoked token stops being accepted.")
            .default_value(Value::Int(60))?
            .min(1)?;
        add_response_signature(&children.array_node("response_signature", None)?)
    }
}

/// The `response_signature` node.
fn add_response_signature<P: Clone>(node: &ArrayNodeDefinition<P>) -> Result<(), ConfigError> {
    let node = node
        .info("Ask the authorization server for a signed introspection response (RFC 9701) and verify it.")
        .can_be_enabled(None)?;
    let discovers = |v: &PhpArray| enabled(&section(v, "discovery"));
    node.validate()
        .if_true_with(move |v| {
            let a = array(v);
            enabled(&a) && !get(&a, "keyset").is_truthy() && !discovers(&a)
        })
        .then_invalid("The \"response_signature\" option needs the keys it verifies the introspection response against: set its \"keyset\", or enable its \"discovery\" to read them from the authorization server metadata.")
        .end()?;
    node.validate()
        .if_true_with(move |v| {
            let a = array(v);
            enabled(&a) && get(&a, "keyset").is_truthy() && discovers(&a)
        })
        .then_invalid("The \"keyset\" and \"discovery\" options of the \"response_signature\" option are exclusive: the keys come either from the configuration or from the authorization server metadata.")
        .end()?;
    let children = node.children();
    children
        .boolean_node("enforce")?
        .info("When enabled (default), a plain JSON introspection response is refused.")
        .default_true()?;
    children
        .array_node("algorithms", Some("algorithm"))?
        .info("The signature algorithms the introspection response is accepted to be signed with, among \"RS256\", \"RS384\", \"RS512\", \"ES256\", \"ES384\", \"ES512\", \"PS256\", \"PS384\" and \"PS512\". Defaults to \"RS256\", which nearly every authorization server signs with; list the ones yours announces in \"introspection_signing_alg_values_supported\" when it signs with another. Another algorithm is accepted once its service is tagged \"security.access_token_handler.oidc.signature_algorithm\". No HMAC algorithm is tagged, so that a public key can never be used as a shared secret.")
        .default_value(Value::Array(php_array!["RS256"]))?
        .requires_at_least_one_element()
        .scalar_prototype()?
        .cannot_be_empty()?;
    children
        .array_node("discovery", None)?
        .info("Read the keys the introspection response is verified against from the RFC 8414 metadata of the authorization server, whose URL is derived from the \"issuer\" this handler already declares. Only the \"jwks_uri\" is read from it: which algorithms are accepted stays declared here, so that an authorization server cannot widen it by announcing more.")
        .can_be_enabled(None)?
        .children()
        .array_node("cache", None)?
        .add_defaults_if_not_set()
        .children()
        .scalar_node("id")?
        .resolves_at_compile_time(true)
        .info("Cache service id the metadata document and the keys it points at are stored in.")
        .default_value(Value::from("cache.security.discovery"))?
        .cannot_be_empty()?;
    children
        .scalar_node("keyset")?
        .info("JSON-encoded JWKSet holding the public keys of your authorization server, the ones it announces at its \"jwks_uri\", which the introspection response is verified against.")
        .default_null()?;
    Ok(())
}
