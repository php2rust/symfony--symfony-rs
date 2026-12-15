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

use php_value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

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

/// `$config[$a][$b]`.
fn nested<'a>(config: &'a PhpArray, a: &str, b: &str) -> &'a Value {
    get(config, a)
        .as_array()
        .map_or(&Value::Null, |a| get(a, b))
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
        let config = config.as_array().cloned().unwrap_or_default();
        let definition = Definition::child("security.access_token_handler.oidc");
        definition.replace_argument(2, get(&config, "audience").clone())?;
        definition.replace_argument(3, get(&config, "issuers").clone())?;
        definition.replace_argument(4, get(&config, "claim").clone())?;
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
            let mut clients = PhpArray::new();
            if let Some(uris) = get(&discovery, "base_uri").as_array() {
                for (_, uri) in uris.iter() {
                    let client = Definition::child(
                        "security.access_token_handler.oidc_discovery.http_client",
                    );
                    client
                        .replace_argument(0, Value::Array(php_array!["base_uri" => uri.clone()]))?;
                    clients
                        .push(Value::from(client))
                        .map_err(|e| Error::logic(e.to_string()))?;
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

            return Ok(());
        }

        let jwkset = Definition::child("security.access_token_handler.oidc.jwkset");
        jwkset.replace_argument(0, get(&config, "keyset").clone())?;
        token_handler_definition.replace_argument(1, jwkset)?;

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
        generator.replace_argument(2, get(&config, "audience").clone())?;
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

    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        let oidc = node.array_node(self.get_key(), None)?;
        oidc.validate()
            .if_true_with(|v| !isset_in(v, "discovery") && !isset_in(v, "keyset"))
            .then_invalid("You must set either \"discovery\" or \"keyset\".")
            .end()?;
        let children = oidc.children();

        let discovery = children
            .array_node("discovery", None)?
            .info("Enable the OIDC discovery.")
            .children();
        discovery
            .array_node("base_uri", None)?
            .accept_and_wrap(&[ExprType::String], None)?
            .info("Base URI of the OIDC server, e.g. \"https://example.com/realms/demo/\". The discovery path is resolved against it as a relative URL, so it must end with a slash when it has a path.")
            .is_required()?
            .scalar_prototype()?;
        discovery
            .array_node("cache", None)?
            .children()
            .scalar_node("id")?
            .info("Cache service id to use to cache the OIDC discovery configuration.")
            .is_required()?
            .cannot_be_empty()?;
        discovery
            .boolean_node("enforce_key_usage_verification")?
            .info("When enabled (default), only keys explicitly designated for signature (via \"use\":\"sig\" or a \"key_ops\" entry containing \"sign\"/\"verify\") are accepted. When disabled, keys without any usage designation are also accepted; keys explicitly restricted to encryption are still rejected.")
            .default_true()?;

        children
            .scalar_node("claim")?
            .info("Claim which contains the user identifier (e.g.: sub, email..).")
            .default_value(Value::from("sub"))?;
        children
            .scalar_node("audience")?
            .info("Audience set in the token, for validation purpose.")
            .is_required()?;
        children
            .array_node("issuers", Some("issuer"))?
            .info("Issuers allowed to generate the token, for validation purpose.")
            .is_required()?
            .scalar_prototype()?;
        children
            .array_node("algorithms", Some("algorithm"))?
            .info("Algorithms used to sign the token.")
            .is_required()?
            .scalar_prototype()?;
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
        Ok(())
    }
}
