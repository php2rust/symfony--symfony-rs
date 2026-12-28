//! Port of Symfony\Bridge\Doctrine\DependencyInjection\Security\UserProvider\EntityFactory.php:
//! the services of the Doctrine user provider (a child definition of the
//! provider service, with the entity class, the identifier property and the
//! entity manager name).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/Security/UserProvider/EntityFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};
use symfony_security_bundle::dependency_injection::security::user_provider::UserProviderFactoryInterface;

/// `final class EntityFactory implements UserProviderFactoryInterface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityFactory {
    key: String,
    provider_id: String,
}

impl EntityFactory {
    /// `new EntityFactory($key, $providerId)`.
    pub fn new(key: impl Into<String>, provider_id: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            provider_id: provider_id.into(),
        }
    }
}

impl UserProviderFactoryInterface for EntityFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &PhpArray) -> Result<()> {
        let value = |name: &str| config.get(&Key::from(name)).cloned().unwrap_or(Value::Null);
        let definition =
            container.set_definition(id, Definition::child(self.provider_id.as_str()))?;
        definition.add_argument(value("class"));
        definition.add_argument(value("property"));
        definition.add_argument(value("manager_name"));
        Ok(())
    }

    fn get_key(&self) -> &str {
        &self.key
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        node.children()
            .scalar_node("class")?
            .is_required()?
            .info("The full entity class name of your user class.")
            .cannot_be_empty()?
            .end()
            .scalar_node("property")?
            .default_null()?
            .end()
            .scalar_node("manager_name")?
            .default_null()?
            .end()
            .end();
        Ok(())
    }
}
