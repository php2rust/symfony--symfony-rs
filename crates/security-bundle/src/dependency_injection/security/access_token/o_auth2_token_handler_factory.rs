//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\OAuth2TokenHandlerFactory.php:
//! `token_handler.oauth2`, the `OAuth2` token introspection handler.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/OAuth2TokenHandlerFactory.php

use php_value::Value;
use symfony_config::Error as ConfigError;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};

/// `class OAuth2TokenHandlerFactory implements TokenHandlerFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OAuth2TokenHandlerFactory;

impl TokenHandlerFactoryInterface for OAuth2TokenHandlerFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, _config: &Value) -> Result<()> {
        container.set_definition(
            id,
            Definition::child("security.access_token_handler.oauth2"),
        )?;
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "oauth2"
    }

    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        node.scalar_node(self.get_key())?;
        Ok(())
    }
}
