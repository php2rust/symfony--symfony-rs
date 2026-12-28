//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\ServiceTokenHandlerFactory.php:
//! `token_handler.id`, a token handler service of the application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/ServiceTokenHandlerFactory.php

use php2rs_compatibility_tools::value::Value;
use symfony_config::Error as ConfigError;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};
use crate::dependency_injection::security_extension::string;

/// `class ServiceTokenHandlerFactory implements TokenHandlerFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ServiceTokenHandlerFactory;

impl TokenHandlerFactoryInterface for ServiceTokenHandlerFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &Value) -> Result<()> {
        container.set_definition(id, Definition::child(&string(config)))?;
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "id"
    }

    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        node.scalar_node(self.get_key())?
            .resolves_at_compile_time(true);
        Ok(())
    }
}
