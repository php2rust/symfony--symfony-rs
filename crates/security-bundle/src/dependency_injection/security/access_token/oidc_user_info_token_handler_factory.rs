//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\OidcUserInfoTokenHandlerFactory.php:
//! `token_handler.oidc_user_info`, the handler that asks the OIDC
//! server's userinfo endpoint.
//!
//! `ContainerBuilder::willBeAvailable()` looks the classes up in the
//! container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/OidcUserInfoTokenHandlerFactory.php

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

use super::oidc_token_handler_factory::HTTP_CLIENT_INTERFACE;
use super::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};
use crate::dependency_injection::security_extension::{get, ref_value, string};
use crate::php::isset;

/// `CacheInterface::class` of symfony/cache-contracts.
pub const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";

/// `class OidcUserInfoTokenHandlerFactory implements TokenHandlerFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OidcUserInfoTokenHandlerFactory;

impl TokenHandlerFactoryInterface for OidcUserInfoTokenHandlerFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &Value) -> Result<()> {
        let config = config.as_array().cloned().unwrap_or_default();
        let client_definition =
            Definition::child("security.access_token_handler.oidc_user_info.http_client");
        client_definition.replace_argument(
            0,
            Value::Array(php_array!["base_uri" => get(&config, "base_uri").clone()]),
        )?;

        if isset(&config, "client") {
            client_definition.set_factory(Value::Array(php_array![
                ref_value(&string(get(&config, "client"))),
                "withOptions",
            ]));
        } else if !container.will_be_available(
            "symfony/http-client",
            HTTP_CLIENT_INTERFACE,
            &["symfony/security-bundle"],
        ) {
            return Err(Error::logic(
                "You cannot use the \"oidc_user_info\" token handler since the HttpClient component is not installed. Try running \"composer require symfony/http-client\".",
            ));
        }

        let token_handler_definition = container.set_definition(
            id,
            Definition::child("security.access_token_handler.oidc_user_info"),
        )?;
        token_handler_definition.set_lazy(true);
        token_handler_definition.replace_argument(0, client_definition)?;
        token_handler_definition.replace_argument(2, get(&config, "claim").clone())?;

        if isset(&config, "discovery") {
            if !container.will_be_available(
                "symfony/cache",
                CACHE_INTERFACE,
                &["symfony/security-bundle"],
            ) {
                return Err(Error::logic(
                    "You cannot use the \"oidc_user_info\" token handler with \"discovery\" since the Cache component is not installed. Try running \"composer require symfony/cache\".",
                ));
            }

            let cache_id = get(&config, "discovery")
                .as_array()
                .and_then(|d| get(d, "cache").as_array())
                .map_or_else(String::new, |c| string(get(c, "id")));
            token_handler_definition.add_method_call(
                "enableDiscovery",
                php_array![ref_value(&cache_id), format!("{id}.oidc_configuration")],
                false,
            )?;
            token_handler_definition.add_tag(
                "kernel.reset",
                php_array!["method" => "reset", "on_invalid" => "ignore"],
            );
        }
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "oidc_user_info"
    }

    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        let user_info = node.array_node(self.get_key(), None)?;
        user_info
            .before_normalization()
            .if_string()
            .then(|v| {
                Ok(Value::Array(php_array![
                    "claim" => "sub",
                    "base_uri" => v,
                ]))
            })
            .end()?;
        let children = user_info.children();
        children
            .scalar_node("base_uri")?
            .info("Base URI of the userinfo endpoint on the OIDC server, or the OIDC server URI to use the discovery (require \"discovery\" to be configured). The latter must end with a slash when it has a path, as the discovery path is resolved against it as a relative URL.")
            .is_required()?
            .cannot_be_empty()?;
        children
            .array_node("discovery", None)?
            .info("Enable the OIDC discovery.")
            .children()
            .array_node("cache", None)?
            .add_defaults_if_not_set()
            .children()
            .scalar_node("id")?
            .resolves_at_compile_time(true)
            .info("Cache service id to use to cache the OIDC discovery configuration.")
            .default_value(Value::from("cache.security.discovery"))?
            .cannot_be_empty()?;
        children
            .scalar_node("claim")?
            .info("Claim which contains the user identifier (e.g. sub, email, etc.).")
            .default_value(Value::from("sub"))?
            .cannot_be_empty()?;
        children
            .scalar_node("client")?
            .resolves_at_compile_time(true)
            .info("HttpClient service id to use to call the OIDC server.");
        Ok(())
    }
}
