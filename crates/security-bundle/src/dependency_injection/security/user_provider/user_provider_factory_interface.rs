//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\UserProvider\UserProviderFactoryInterface.php:
//! a factory of the user providers of one provider configuration key
//! (`memory`, `ldap`, ...).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/UserProvider/UserProviderFactoryInterface.php

use std::fmt::Debug;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `interface UserProviderFactoryInterface`.
pub trait UserProviderFactoryInterface: Debug + Send + Sync {
    /// `create($container, $id, $config)`.
    ///
    /// # Errors
    ///
    /// A container error.
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &PhpArray) -> Result<()>;

    /// `getKey()`.
    fn get_key(&self) -> &str;

    /// `addConfiguration(NodeDefinition $builder)`.
    ///
    /// # Errors
    ///
    /// A configuration builder error.
    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError>;
}
