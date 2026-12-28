//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\HttpBasicFactory.php:
//! the `http_basic` firewall key (`security.authenticator.http_basic.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/HttpBasicFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::AuthenticatorFactoryInterface;
use super::authenticator_factory_interface::Authenticators;

/// `class HttpBasicFactory implements AuthenticatorFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HttpBasicFactory;

impl HttpBasicFactory {
    /// `HttpBasicFactory::PRIORITY`.
    pub const PRIORITY: i64 = -50;
}

impl AuthenticatorFactoryInterface for HttpBasicFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "http-basic"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        builder
            .children()
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("realm")?
            .default_value(Value::from("Secured Area"))?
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
        let authenticator_id = format!("security.authenticator.http_basic.{firewall_name}");
        let realm = config
            .get(&Key::from("realm"))
            .cloned()
            .unwrap_or(Value::Null);
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.http_basic"),
        )?;
        authenticator.replace_argument(0, realm)?;
        authenticator.replace_argument(
            1,
            Value::from(Reference::new(user_provider_id.unwrap_or_default())),
        )?;

        Ok(Authenticators::One(authenticator_id))
    }
}
