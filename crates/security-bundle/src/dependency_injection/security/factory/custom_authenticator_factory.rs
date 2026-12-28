//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\CustomAuthenticatorFactory.php:
//! the `custom_authenticators` firewall key (`custom_authenticator` in
//! XML and as a single value), the authenticator services of the
//! application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/CustomAuthenticatorFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::AuthenticatorFactoryInterface;
use super::authenticator_factory_interface::Authenticators;
use crate::dependency_injection::security_extension::string;

/// `class CustomAuthenticatorFactory implements AuthenticatorFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CustomAuthenticatorFactory;

impl AuthenticatorFactoryInterface for CustomAuthenticatorFactory {
    fn get_priority(&self) -> i64 {
        0
    }

    fn get_key(&self) -> &'static str {
        "custom_authenticators"
    }

    fn configure_firewall(&self, firewall: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        // get the parent array node builder ("firewalls") from inside the children builder
        firewall
            .fix_xml_config("custom_authenticator", None)
            .validate()
            .if_true_with(|v| {
                v.as_array()
                    .and_then(|v| v.get(&Key::from("custom_authenticators")))
                    .is_some_and(|a| !a.is_null() && !a.is_truthy())
            })
            .then(|v| {
                let mut v = v.as_array().cloned().unwrap_or_default();
                v.remove(&Key::from("custom_authenticators"));
                Ok(Value::Array(v))
            })
            .end()?;
        Ok(())
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        builder
            .resolves_at_compile_time(true)
            .info("An array of service ids for all of your \"authenticators\".")
            .requires_at_least_one_element()
            .prototype("scalar")?;
        Ok(())
    }

    fn create_authenticator(
        &self,
        _container: &mut ContainerBuilder,
        _firewall_name: &str,
        config: &PhpArray,
        _user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        Ok(Authenticators::Many(
            config.iter().map(|(_, id)| string(id)).collect(),
        ))
    }
}
