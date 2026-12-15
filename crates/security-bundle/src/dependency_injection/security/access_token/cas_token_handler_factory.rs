//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\AccessToken\CasTokenHandlerFactory.php:
//! `token_handler.cas`, the CAS 2 token handler.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/AccessToken/CasTokenHandlerFactory.php

use php_value::{Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};
use crate::dependency_injection::security_extension::{get, ref_value, string};

/// `Cas2Handler::class`.
const CAS2_HANDLER: &str = "Symfony\\Component\\Security\\Http\\AccessToken\\Cas\\Cas2Handler";

/// `class CasTokenHandlerFactory implements TokenHandlerFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CasTokenHandlerFactory;

impl TokenHandlerFactoryInterface for CasTokenHandlerFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &Value) -> Result<()> {
        let config = config.as_array().cloned().unwrap_or_default();
        container.set_definition(id, Definition::child("security.access_token_handler.cas"))?;

        let http_client = get(&config, "http_client");
        container
            .register("security.access_token_handler.cas", Some(CAS2_HANDLER))?
            .set_arguments(php_array![
                ref_value("request_stack"),
                get(&config, "validation_url").clone(),
                get(&config, "prefix").clone(),
                if http_client.is_truthy() {
                    ref_value(&string(http_client))
                } else {
                    Value::Null
                },
            ]);
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "cas"
    }

    fn add_configuration(&self, node: &TokenHandlerNodeBuilder) -> Result<(), ConfigError> {
        let children = node.array_node(self.get_key(), None)?.children();
        children
            .scalar_node("validation_url")?
            .info("CAS server validation URL")
            .is_required()?;
        children
            .scalar_node("prefix")?
            .info("CAS prefix")
            .default_value(Value::from("cas"))?;
        children
            .scalar_node("http_client")?
            .info("HTTP Client service")
            .default_null()?;
        Ok(())
    }
}
