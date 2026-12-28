//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\AuthenticatorFactoryInterface.php:
//! a factory of the authenticators of one firewall configuration key
//! (`form_login`, `http_basic`, ...).
//!
//! The marker interfaces upstream checks with `instanceof`
//! (`AbstractFactory`, `StatelessAuthenticatorFactoryInterface`,
//! `FirewallListenerFactoryInterface`, `PrependExtensionInterface`) are
//! methods with defaults here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/AuthenticatorFactoryInterface.php DependencyInjection/Security/Factory/StatelessAuthenticatorFactoryInterface.php DependencyInjection/Security/Factory/FirewallListenerFactoryInterface.php

use std::fmt::Debug;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// The authenticator service id(s) `createAuthenticator()` returns
/// (`string|string[]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Authenticators {
    /// One service id.
    One(String),
    /// Several service ids.
    Many(Vec<String>),
}

/// `interface AuthenticatorFactoryInterface`.
pub trait AuthenticatorFactoryInterface: Debug + Send + Sync {
    /// `getPriority()`: the priority at which the authenticator is called.
    fn get_priority(&self) -> i64;

    /// `getKey()`: the configuration key of the firewall.
    fn get_key(&self) -> &str;

    /// `addConfiguration(NodeDefinition $builder)`.
    ///
    /// # Errors
    ///
    /// A configuration builder error.
    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError>;

    /// `createAuthenticator($container, $firewallName, $config, $userProviderId)`.
    ///
    /// # Errors
    ///
    /// A container error.
    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators>;

    /// What `addConfiguration()` does to the firewall node it reaches with
    /// `$builder->end()->end()` (the node handed to `add_configuration()`
    /// has no parent here). Called just before `add_configuration()`.
    ///
    /// # Errors
    ///
    /// A configuration builder error.
    fn configure_firewall(&self, firewall: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        let _ = firewall;
        Ok(())
    }

    /// `$factory instanceof AbstractFactory`.
    fn is_abstract_factory(&self) -> bool {
        false
    }

    /// `$factory instanceof StatelessAuthenticatorFactoryInterface`.
    fn is_stateless(&self) -> bool {
        false
    }

    /// `FirewallListenerFactoryInterface::createListeners()`, or `None`
    /// when the factory does not implement it.
    ///
    /// # Errors
    ///
    /// A container error.
    fn create_listeners(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
    ) -> Option<Result<Vec<String>>> {
        let _ = (container, firewall_name, config);
        None
    }

    /// `PrependExtensionInterface::prepend()`, when the factory
    /// implements it.
    ///
    /// # Errors
    ///
    /// A container error.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        let _ = container;
        Ok(())
    }
}
