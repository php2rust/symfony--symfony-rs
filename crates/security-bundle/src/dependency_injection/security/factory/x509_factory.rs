//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\X509Factory.php:
//! the `x509` firewall key (`security.authenticator.x509.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/X509Factory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::AuthenticatorFactoryInterface;
use super::authenticator_factory_interface::Authenticators;

/// `class X509Factory implements AuthenticatorFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct X509Factory;

impl X509Factory {
    /// `X509Factory::PRIORITY`.
    pub const PRIORITY: i64 = -10;
}

/// `$config[$key]`.
fn option(config: &PhpArray, key: &str) -> Value {
    config.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

impl AuthenticatorFactoryInterface for X509Factory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "x509"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        node.children()
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("user")?
            .default_value(Value::from("SSL_CLIENT_S_DN_Email"))?
            .end()
            .scalar_node("credentials")?
            .default_value(Value::from("SSL_CLIENT_S_DN"))?
            .end()
            .scalar_node("user_identifier")?
            .default_value(Value::from("emailAddress"))?
            .end()
            .end();
        Ok(())
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let authenticator_id = format!("security.authenticator.x509.{firewall_name}");
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.x509"),
        )?;
        authenticator.replace_argument(
            0,
            Value::from(Reference::new(user_provider_id.unwrap_or_default())),
        )?;
        authenticator.replace_argument(2, Value::from(firewall_name))?;
        authenticator.replace_argument(3, option(config, "user"))?;
        authenticator.replace_argument(4, option(config, "credentials"))?;
        authenticator.replace_argument(6, option(config, "user_identifier"))?;

        Ok(Authenticators::One(authenticator_id))
    }
}
