//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\TokenHandlerFactoryInterface.php:
//! a factory of one key of `access_token.token_handler`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/TokenHandlerFactoryInterface.php

use std::fmt::Debug;

use php2rs_compatibility_tools::value::Value;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::{ArrayNodeDefinition, NodeBuilder};
use symfony_dependency_injection::{ContainerBuilder, Result};

/// The children builder of the `token_handler` node.
pub type TokenHandlerNodeBuilder =
    NodeBuilder<ArrayNodeDefinition<NodeBuilder<ArrayNodeDefinition>>>;

/// `interface TokenHandlerFactoryInterface`.
pub trait TokenHandlerFactoryInterface: Debug + Send + Sync {
    /// `create($container, $id, $config)`: creates a generic token
    /// handler service. `config` is `array|string`.
    ///
    /// # Errors
    ///
    /// A container error, or upstream's `LogicException` when a package
    /// the handler needs is not available.
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &Value) -> Result<()>;

    /// `getKey()`: the generic token handler configuration key.
    fn get_key(&self) -> &str;

    /// `addConfiguration($node)`: adds the generic token handler
    /// configuration.
    ///
    /// # Errors
    ///
    /// A configuration builder error.
    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError>;
}
