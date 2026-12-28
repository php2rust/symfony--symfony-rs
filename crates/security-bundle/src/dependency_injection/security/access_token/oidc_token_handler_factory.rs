//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\OidcTokenHandlerFactory.php:
//! `token_handler.oidc`, the OIDC token handler (a `JWKSet`, or the OIDC
//! discovery) and the `security:oidc:generate-token` generators.
//!
//! `ContainerBuilder::willBeAvailable()` and `class_exists()` look the
//! classes up in the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/OidcTokenHandlerFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::ExprType;
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};
use symfony_deprecation_contracts::trigger_deprecation;

use super::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};
use crate::dependency_injection::security_extension::{get, ref_value, string};
use crate::php::{isset, isset_in};

/// `Algorithm::class` of web-token/jwt-library.
pub const JOSE_ALGORITHM: &str = "Jose\\Component\\Core\\Algorithm";

/// `HttpClientInterface::class`.
pub const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

/// `OidcTokenGenerateCommand::class`.
pub const OIDC_TOKEN_GENERATE_COMMAND: &str =
    "Symfony\\Component\\Security\\Http\\Command\\OidcTokenGenerateCommand";

/// The check of `discovery.check_issuer`: it lists only `base_uri`s, and
/// expects each issuer from one of them.
fn check_issuers(v: Value) -> Result<Value, ConfigError> {
    let Some(discovery) = v.as_array() else {
        return Ok(v);
    };
    let Some(check_issuer) = get(discovery, "check_issuer").as_array() else {
        return Ok(v);
    };
    let uris: Vec<String> = get(discovery, "base_uri")
        .as_array()
        .map_or_else(Vec::new, |uris| uris.values().map(string).collect());

    let unknown: Vec<String> = check_issuer
        .keys()
        .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
        .filter(|key| !uris.contains(key))
        .collect();
    if !unknown.is_empty() {
        return Err(ConfigError::new(
            ConfigClass::InvalidArgument,
            format!(
                "The \"check_issuer\" option lists \"{}\", which is not a \"base_uri\".",
                unknown.join("\", \"")
            ),
        ));
    }

    let mut issuers: Vec<String> = Vec::new();
    for uri in uris {
        let issuer = match check_issuer.get(&Key::from(uri.as_str())) {
            None | Some(Value::Null) => uri,
            Some(issuer) => string(issuer),
        };
        let key = issuer.trim_end_matches('/').to_owned();

        if issuers.contains(&key) {
            return Err(ConfigError::new(
                ConfigClass::InvalidArgument,
                format!(
                    "The \"check_issuer\" option expects the issuer \"{issuer}\" from more than one \"base_uri\"."
                ),
            ));
        }

        issuers.push(key);
    }

    Ok(v)
}

/// `$config[$a][$b]`.
fn nested<'a>(config: &'a PhpArray, a: &str, b: &str) -> &'a Value {
    get(config, a)
        .as_array()
        .map_or(&Value::Null, |a| get(a, b))
}

/// The `audience` of a handler: a lone identifier is passed as it was
/// given, so that an environment variable holding the whole list, as
/// `%env(json:AUDIENCES)%` does, reaches the handler as the list it
/// resolves to.
pub fn audience(config: &PhpArray) -> Value {
    let audience = get(config, "audience");
    match audience.as_array() {
        Some(list) if list.len() == 1 => list
            .get(&Key::Int(0))
            .cloned()
            .unwrap_or_else(|| audience.clone()),
        _ => audience.clone(),
    }
}

/// `class OidcTokenHandlerFactory implements TokenHandlerFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OidcTokenHandlerFactory;

impl TokenHandlerFactoryInterface for OidcTokenHandlerFactory {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &Value) -> Result<()> {
        let mut config = config.as_array().cloned().unwrap_or_default();
        if get(&config, "enforce_at_jwt_type").is_null() {
            trigger_deprecation(
                b"symfony/security-bundle",
                b"8.2",
                b"Not setting the \"enforce_at_jwt_type\" option of the \"oidc\" token handler is deprecated, set it explicitly; it will default to true in 9.0.",
            );

            config.insert("enforce_at_jwt_type", Value::Bool(false));
        }

        let audience = audience(&config);

        let definition = Definition::child("security.access_token_handler.oidc");
        definition.set_lazy(true);
        definition.replace_argument(2, audience.clone())?;
        definition.replace_argument(3, get(&config, "issuers").clone())?;
        definition.replace_argument(4, get(&config, "claim").clone())?;
        definition.replace_argument(7, get(&config, "allowed_time_drift").clone())?;
        definition.replace_argument(8, get(&config, "enforce_at_jwt_type").clone())?;
        definition.add_tag("container.reversible", PhpArray::new());
        let token_handler_definition = container.set_definition(id, definition)?;

        if !container.will_be_available(
            "web-token/jwt-library",
            JOSE_ALGORITHM,
            &["symfony/security-bundle"],
        ) {
            return Err(Error::logic(
                "You cannot use the \"oidc\" token handler since \"web-token/jwt-library\" is not installed. Try running \"composer require web-token/jwt-library\".",
            ));
        }

        let signature = Definition::child("security.access_token_handler.oidc.signature");
        signature.replace_argument(0, get(&config, "algorithms").clone())?;
        token_handler_definition.replace_argument(0, signature)?;

        if nested(&config, "encryption", "enabled").is_truthy() {
            let algorithm_manager =
                Definition::child("security.access_token_handler.oidc.encryption");
            algorithm_manager
                .replace_argument(0, nested(&config, "encryption", "algorithms").clone())?;
            let keyset = Definition::child("security.access_token_handler.oidc.jwkset");
            keyset.replace_argument(0, nested(&config, "encryption", "keyset").clone())?;

            token_handler_definition.add_method_call(
                "enableJweSupport",
                php_array![
                    keyset,
                    algorithm_manager,
                    nested(&config, "encryption", "enforce").clone(),
                ],
                false,
            )?;
        }

        if isset(&config, "discovery") {
            if !container.will_be_available(
                "symfony/http-client",
                HTTP_CLIENT_INTERFACE,
                &["symfony/security-bundle"],
            ) {
                return Err(Error::logic(
                    "You cannot use the \"oidc\" token handler with \"discovery\" since the HttpClient component is not installed. Try running \"composer require symfony/http-client\".",
                ));
            }

            // disable JWKSet argument
            token_handler_definition.replace_argument(1, Value::Null)?;

            let discovery = get(&config, "discovery")
                .as_array()
                .cloned()
                .unwrap_or_default();
            let check_issuer = get(&discovery, "check_issuer").as_array();
            let mut clients = PhpArray::new();
            if let Some(uris) = get(&discovery, "base_uri").as_array() {
                for (_, uri) in uris.iter() {
                    let client = Definition::child(
                        "security.access_token_handler.oidc_discovery.http_client",
                    );
                    client
                        .replace_argument(0, Value::Array(php_array!["base_uri" => uri.clone()]))?;

                    if let Some(check_issuer) = check_issuer {
                        // OIDC Discovery 1.0 §4.1 builds the discovery URL by appending the well-known path to the issuer
                        let issuer = check_issuer
                            .get(&Key::from(string(uri).as_str()))
                            .filter(|issuer| !issuer.is_null())
                            .unwrap_or(uri);
                        clients.insert(string(issuer).as_str(), Value::from(client));
                    } else {
                        clients
                            .push(Value::from(client))
                            .map_err(|e| Error::logic(e.to_string()))?;
                    }
                }
            }

            token_handler_definition.add_method_call(
                "enableDiscovery",
                php_array![
                    ref_value(&string(nested(&discovery, "cache", "id"))),
                    Value::Array(clients),
                    format!("{id}.oidc_configuration"),
                    get(&discovery, "enforce_key_usage_verification").clone(),
                ],
                false,
            )?;

            token_handler_definition.add_tag(
                "kernel.reset",
                php_array!["method" => "reset", "on_invalid" => "ignore"],
            );

            return Ok(());
        }

        let jwkset = Definition::child("security.access_token_handler.oidc.jwkset");
        jwkset.replace_argument(0, get(&config, "keyset").clone())?;
        token_handler_definition.replace_argument(1, jwkset)?;

        // Generate command
        if container
            .class_registry()
            .class(OIDC_TOKEN_GENERATE_COMMAND)
            .is_none()
        {
            return Ok(());
        }

        if !container.has_definition("security.access_token_handler.oidc.command.generate") {
            container
                .register(
                    "security.access_token_handler.oidc.command.generate",
                    Some(OIDC_TOKEN_GENERATE_COMMAND),
                )?
                .set_arguments(php_array![ref_value("clock")])
                .add_tag("console.command", PhpArray::new());
        }

        let firewall = id
            .strip_prefix("security.access_token_handler.")
            .unwrap_or_default();
        let generator = Definition::child("security.access_token_handler.oidc.generator");
        let signature = Definition::child("security.access_token_handler.oidc.signature");
        signature.replace_argument(0, get(&config, "algorithms").clone())?;
        let jwkset = Definition::child("security.access_token_handler.oidc.jwkset");
        jwkset.replace_argument(0, get(&config, "keyset").clone())?;
        generator.replace_argument(0, signature)?;
        generator.replace_argument(1, jwkset)?;
        generator.replace_argument(2, audience)?;
        generator.replace_argument(3, get(&config, "issuers").clone())?;
        generator.replace_argument(4, get(&config, "claim").clone())?;
        container
            .get_definition("security.access_token_handler.oidc.command.generate")?
            .add_method_call(
                "addGenerator",
                php_array![
                    firewall,
                    generator,
                    get(&config, "algorithms").clone(),
                    get(&config, "issuers").clone(),
                ],
                false,
            )?;

        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "oidc"
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        let oidc = node.array_node(self.get_key(), None)?;
        oidc.validate()
            .if_true_with(|v| !isset_in(v, "discovery") && !isset_in(v, "keyset"))
            .then_invalid("You must set either \"discovery\" or \"keyset\".")
            .end()?;
        oidc.validate()
            .if_true_with(|v| {
                !isset_in(v, "discovery")
                    && !v.as_array().is_some_and(|v| get(v, "issuers").is_truthy())
            })
            .then_invalid("You must set \"issuers\" when \"discovery\" is not set.")
            .end()?;
        let children = oidc.children();

        let discovery = children
            .array_node("discovery", None)?
            .info("Enable the OIDC discovery.");
        discovery.validate().always_then(check_issuers).end()?;
        let discovery = discovery.children();
        discovery
            .array_node("base_uri", None)?
            .accept_and_wrap(&[ExprType::String], None)?
            .info("Base URI of the OIDC server, e.g. \"https://example.com/realms/demo/\". The discovery path is resolved against it as a relative URL, so it must end with a slash when it has a path.")
            .is_required()?
            .scalar_prototype()?;
        discovery
            .array_node("cache", None)?
            .add_defaults_if_not_set()
            .children()
            .scalar_node("id")?
            .resolves_at_compile_time(true)
            .info("Cache service id to use to cache the OIDC discovery configuration.")
            .default_value(Value::from("cache.security.discovery"))?
            .cannot_be_empty()?;
        discovery
            .boolean_node("enforce_key_usage_verification")?
            .info("When enabled (default), only keys explicitly designated for signature (via \"use\":\"sig\" or a \"key_ops\" entry containing \"sign\"/\"verify\") are accepted. When disabled, keys without any usage designation are also accepted; keys explicitly restricted to encryption are still rejected.")
            .default_true()?;
        let check_issuer = discovery
            .array_node("check_issuer", None)?
            .info("Whether the discovery document of each \"base_uri\" must announce that URL as its issuer, a trailing slash aside, so that its keys only verify the tokens of that issuer. A map from \"base_uri\" to issuer turns the check on and expects the given issuer from the listed ones instead.")
            .use_attribute_as_key("base_uri", true)
            .normalize_keys(false)
            .can_be_unset(true)
            .default_null()?
            .treat_null_like(Value::Bool(false));
        check_issuer
            .before_normalization()
            .if_true()
            .then(|_| Ok(Value::Array(PhpArray::new())))
            .end()?;
        check_issuer.string_prototype()?.cannot_be_empty()?;

        children
            .scalar_node("claim")?
            .info("Claim which contains the user identifier (e.g.: sub, email..).")
            .default_value(Value::from("sub"))?;
        children
            .array_node("audience", None)?
            .info("Identifiers of this resource server, one of which the \"aud\" of the token must name. A single identifier may be given as a string. Defaults to the \"resource\" of \"resource_metadata\" when it is a URL.")
            .accept_and_wrap(&[ExprType::String], None)?
            .scalar_prototype()?
            .cannot_be_empty()?;
        children
            .array_node("issuers", Some("issuer"))?
            .info("Issuers allowed to generate the token, for validation purpose. When \"discovery\" is set, defaults to the issuers that the discovery documents announce.")
            .scalar_prototype()?;
        children
            .array_node("algorithms", Some("algorithm"))?
            .info("The signature algorithms the token is accepted to be signed with, among \"RS256\", \"RS384\", \"RS512\", \"ES256\", \"ES384\", \"ES512\", \"PS256\", \"PS384\" and \"PS512\". Defaults to \"RS256\", the only algorithm OIDC Core 1.0 requires providers to support; list the one your provider announces in \"id_token_signing_alg_values_supported\" when it signs with another. Another algorithm is accepted once its service is tagged \"security.access_token_handler.oidc.signature_algorithm\". No HMAC algorithm is tagged, so that a public key can never be used as a shared secret.")
            .default_value(Value::Array(php_array!["RS256"]))?
            .requires_at_least_one_element()
            .scalar_prototype()?
            .cannot_be_empty()?;
        children.scalar_node("keyset")?.info(
            "JSON-encoded JWKSet used to sign the token (must contain a list of valid public keys).",
        );

        let encryption = children
            .array_node("encryption", None)?
            .can_be_enabled(None)?
            .children();
        encryption
            .boolean_node("enforce")?
            .info("When enabled, the token shall be encrypted.")
            .default_false()?;
        encryption
            .array_node("algorithms", Some("algorithm"))?
            .info("Algorithms used to decrypt the token.")
            .is_required()?
            .requires_at_least_one_element()
            .scalar_prototype()?;
        encryption
            .scalar_node("keyset")?
            .info("JSON-encoded JWKSet used to decrypt the token (must contain a list of valid private keys).")
            .is_required()?;

        children
            .integer_node("allowed_time_drift")?
            .info("Allowed time drift in seconds for token validation (iat, nbf, exp claims).")
            .default_value(Value::Int(0))?
            .min(0)?;
        children
            .boolean_node("enforce_at_jwt_type")?
            .info("When enabled, the \"typ\" header of the token must be \"at+jwt\" or \"application/at+jwt\", as RFC 9068 requires from a JWT access token. This rejects the ID tokens issued for the same audience. Disable it only for providers that do not follow the profile. Defaults to false in 8.2 and to true as of 9.0.")
            .default_null()?;
        Ok(())
    }
}
