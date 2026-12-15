//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\AccessTokenFactory.php:
//! the `access_token` firewall key (`security.authenticator.access_token.<firewall>`,
//! its token extractors and its token handler).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/AccessTokenFactory.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::authenticator_factory_interface::Authenticators;
use super::{AbstractFactory, AuthenticatorFactoryInterface};
use crate::dependency_injection::security::access_token::TokenHandlerFactoryInterface;
use crate::dependency_injection::security_extension::{get, ref_value, string};
use crate::php::isset;

/// `final class AccessTokenFactory extends AbstractFactory implements
/// StatelessAuthenticatorFactoryInterface`.
#[derive(Debug, Clone)]
pub struct AccessTokenFactory {
    parent: AbstractFactory,
    token_handler_factories: Vec<Arc<dyn TokenHandlerFactoryInterface>>,
}

impl AccessTokenFactory {
    /// `AccessTokenFactory::PRIORITY`.
    const PRIORITY: i64 = -40;

    /// `new AccessTokenFactory($tokenHandlerFactories)`.
    pub fn new(token_handler_factories: Vec<Arc<dyn TokenHandlerFactoryInterface>>) -> Self {
        Self {
            parent: AbstractFactory::empty(),
            token_handler_factories,
        }
    }

    /// `createExtractor($container, $firewallName, $extractors)`.
    fn create_extractor(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        extractors: &Value,
    ) -> Result<String> {
        let extractors: Vec<String> = extractors.as_array().map_or_else(Vec::new, |a| {
            a.iter()
                .map(|(_, extractor)| {
                    let extractor = string(extractor);
                    match extractor.as_str() {
                        "query_string" => "security.access_token_extractor.query_string".to_owned(),
                        "request_body" => "security.access_token_extractor.request_body".to_owned(),
                        "header" => "security.access_token_extractor.header".to_owned(),
                        _ => extractor,
                    }
                })
                .collect()
        });

        if let [extractor] = extractors.as_slice() {
            return Ok(extractor.clone());
        }
        let extractor_id =
            format!("security.authenticator.access_token.chain_extractor.{firewall_name}");
        container
            .set_definition(
                &extractor_id,
                Definition::child("security.authenticator.access_token.chain_extractor"),
            )?
            .replace_argument(
                0,
                Value::Array(PhpArray::list(extractors.iter().map(|id| ref_value(id)))),
            )?;

        Ok(extractor_id)
    }

    /// `createTokenHandler($container, $firewallName, $config, $userProviderId)`.
    fn create_token_handler(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
    ) -> Result<String> {
        let id = format!("security.access_token_handler.{firewall_name}");
        let Some((key, value)) = config.iter().next() else {
            return Ok(id);
        };
        let key = String::from_utf8_lossy(&key.bytes()).into_owned();

        for factory in &self.token_handler_factories {
            if key != factory.get_key() {
                continue;
            }

            factory.create(container, &id, value)?;
        }

        Ok(id)
    }
}

/// An `InvalidConfigurationException` thrown in a validation closure.
fn invalid(message: &str) -> ConfigError {
    ConfigError::new(ConfigClass::InvalidConfiguration, message)
}

impl AuthenticatorFactoryInterface for AccessTokenFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "access_token"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(node)?;

        let builder = node.children();
        builder.scalar_node("realm")?.default_null()?;
        builder
            .array_node("token_extractors", Some("token_extractor"))?
            .accept_and_wrap(&[ExprType::String], None)?
            .cannot_be_empty()?
            .default_value(Value::Array(php_array![
                "security.access_token_extractor.header"
            ]))?
            .scalar_prototype()?;

        let token_handler = builder
            .array_node("token_handler", None)?
            .example(Value::Array(php_array![
                "id" => "App\\Security\\CustomTokenHandler"
            ]))?
            .accept_and_wrap(&[ExprType::String], Some(b"id"))?;
        token_handler
            .validate()
            .if_true_with(|v| v.as_array().is_some_and(|a| 1 < a.len()))
            .then(|_| Err(invalid("You cannot configure multiple token handlers.")))
            .end()?;
        // "isRequired" must be set otherwise the following custom validation is not called
        token_handler.is_required()?;
        token_handler
            .validate()
            .if_true_with(|v| v.as_array().is_some_and(PhpArray::is_empty))
            .then(|_| Err(invalid("You must set a token handler.")))
            .end()?;
        let token_handler_node_builder = token_handler.children();

        for factory in &self.token_handler_factories {
            factory.add_configuration(&token_handler_node_builder)?;
        }
        Ok(())
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.get_key();
        let success_handler = if isset(config, "success_handler") {
            ref_value(&self.parent.create_authentication_success_handler(
                key,
                container,
                firewall_name,
                config,
            )?)
        } else {
            Value::Null
        };
        let failure_handler = if isset(config, "failure_handler") {
            ref_value(&self.parent.create_authentication_failure_handler(
                key,
                container,
                firewall_name,
                config,
            )?)
        } else {
            Value::Null
        };
        let authenticator_id = format!("security.authenticator.access_token.{firewall_name}");
        let extractor_id =
            Self::create_extractor(container, firewall_name, get(config, "token_extractors"))?;
        let token_handler = get(config, "token_handler")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let token_handler_id =
            self.create_token_handler(container, firewall_name, &token_handler)?;

        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.access_token"),
        )?;
        authenticator.replace_argument(0, ref_value(&token_handler_id))?;
        authenticator.replace_argument(1, ref_value(&extractor_id))?;
        authenticator.replace_argument(
            2,
            user_provider_id
                .filter(|id| !id.is_empty() && *id != "0")
                .map_or(Value::Null, ref_value),
        )?;
        authenticator.replace_argument(3, success_handler)?;
        authenticator.replace_argument(4, failure_handler)?;
        authenticator.replace_argument(5, get(config, "realm").clone())?;

        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }

    fn is_stateless(&self) -> bool {
        true
    }
}
