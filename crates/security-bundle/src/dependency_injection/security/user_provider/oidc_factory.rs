//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\UserProvider\OidcFactory.php:
//! the `oidc` user provider (`security.user.provider.oidc`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/UserProvider/OidcFactory.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::UserProviderFactoryInterface;

/// `class OidcFactory implements UserProviderFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OidcFactory;

impl UserProviderFactoryInterface for OidcFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, _config: &PhpArray) -> Result<()> {
        container.set_definition(id, Definition::child("security.user.provider.oidc"))?;
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "oidc"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        builder
            .before_normalization()
            .if_true_with(|v| v.is_null() || v.as_array().is_some_and(PhpArray::is_empty))
            .then(|_| Ok(Value::Array(php_array!["enabled" => true])))
            .end()?;

        builder
            .children()
            .boolean_node("enabled")?
            .default_true()?
            .info("Internal marker; the OIDC provider has no configuration options.");
        Ok(())
    }
}
