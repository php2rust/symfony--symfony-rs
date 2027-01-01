//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\JsonLoginFactory.php:
//! the `json_login` firewall key
//! (`security.authenticator.json_login.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/JsonLoginFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::authenticator_factory_interface::Authenticators;
use super::{AbstractFactory, AuthenticatorFactoryInterface};

/// `class JsonLoginFactory extends AbstractFactory`.
#[derive(Debug, Clone)]
pub struct JsonLoginFactory {
    parent: AbstractFactory,
}

impl JsonLoginFactory {
    /// `JsonLoginFactory::PRIORITY`.
    pub const PRIORITY: i64 = -40;

    /// `new JsonLoginFactory()`.
    pub fn new() -> Self {
        let mut parent = AbstractFactory::default();
        parent.add_option("username_path", "username");
        parent.add_option("password_path", "password");
        parent.clear_handler_options();
        Self { parent }
    }
}

impl Default for JsonLoginFactory {
    fn default() -> Self {
        Self::new()
    }
}

/// `isset($config[$key])`.
fn isset(config: &PhpArray, key: &str) -> bool {
    config
        .get(&Key::from(key))
        .is_some_and(|value| !value.is_null())
}

impl AuthenticatorFactoryInterface for JsonLoginFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "json-login"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(builder)
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.get_key();
        let authenticator_id = format!("security.authenticator.json_login.{firewall_name}");
        let mut options = PhpArray::new();
        for (name, value) in config.iter() {
            if self.parent.options().contains_key(name) {
                options.insert(name.clone(), value.clone());
            }
        }
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.json_login"),
        )?;
        let success_handler = if isset(config, "success_handler") {
            Value::from(Reference::new(
                &self.parent.create_authentication_success_handler(
                    key,
                    container,
                    firewall_name,
                    config,
                )?,
            ))
        } else {
            Value::Null
        };
        let failure_handler = if isset(config, "failure_handler") {
            Value::from(Reference::new(
                &self.parent.create_authentication_failure_handler(
                    key,
                    container,
                    firewall_name,
                    config,
                )?,
            ))
        } else {
            Value::Null
        };
        authenticator.replace_argument(
            1,
            Value::from(Reference::new(user_provider_id.unwrap_or_default())),
        )?;
        authenticator.replace_argument(2, success_handler)?;
        authenticator.replace_argument(3, failure_handler)?;
        authenticator.replace_argument(4, Value::Array(options))?;

        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }
}
