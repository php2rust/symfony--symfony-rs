//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\RemoteUserFactory.php:
//! the `remote_user` firewall key
//! (`security.authenticator.remote_user.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/RemoteUserFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::AuthenticatorFactoryInterface;
use super::authenticator_factory_interface::Authenticators;

/// `class RemoteUserFactory implements AuthenticatorFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoteUserFactory;

impl RemoteUserFactory {
    /// `RemoteUserFactory::PRIORITY`.
    pub const PRIORITY: i64 = -10;
}

impl AuthenticatorFactoryInterface for RemoteUserFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "remote-user"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        node.children()
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("user")?
            .default_value(Value::from("REMOTE_USER"))?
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
        let authenticator_id = format!("security.authenticator.remote_user.{firewall_name}");
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.remote_user"),
        )?;
        authenticator.replace_argument(
            0,
            Value::from(Reference::new(user_provider_id.unwrap_or_default())),
        )?;
        authenticator.replace_argument(2, Value::from(firewall_name))?;
        authenticator.replace_argument(
            3,
            config
                .get(&Key::from("user"))
                .cloned()
                .unwrap_or(Value::Null),
        )?;

        Ok(Authenticators::One(authenticator_id))
    }
}
