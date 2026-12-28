//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\UserProvider\InMemoryFactory.php:
//! the `memory` user provider (`security.user.provider.in_memory` with
//! the configured users).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/UserProvider/InMemoryFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Parameter, Result};

use super::UserProviderFactoryInterface;
use crate::php::split_commas_value;

/// `class InMemoryFactory implements UserProviderFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct InMemoryFactory;

impl InMemoryFactory {
    /// `new InMemoryFactory()`.
    pub const fn new() -> Self {
        Self
    }
}

impl UserProviderFactoryInterface for InMemoryFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &PhpArray) -> Result<()> {
        let definition =
            container.set_definition(id, Definition::child("security.user.provider.in_memory"))?;
        let default_password = Value::from(Parameter::new("container.build_id"));
        let mut users = PhpArray::new();

        if let Some(Value::Array(configured)) = config.get(&Key::from("users")) {
            for (username, user) in configured.iter() {
                let user = user.as_array().cloned().unwrap_or_default();
                let password = match user.get(&Key::from("password")) {
                    None | Some(Value::Null) => default_password.clone(),
                    Some(password) => Value::String(password.to_php_string().unwrap_or_default()),
                };
                let mut entry = PhpArray::new();
                entry.insert("password", password);
                entry.insert(
                    "roles",
                    user.get(&Key::from("roles"))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                users.insert(username.clone(), Value::Array(entry));
            }
        }

        definition.add_argument(Value::Array(users));
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "memory"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        node.children()
            .array_node("users", Some("user"))?
            .use_attribute_as_key("identifier", true)
            .normalize_keys(false)
            .array_prototype()?
            .children()
            .scalar_node("password")?
            .default_null()?
            .end()
            .array_node("roles", None)?
            .before_normalization()
            .if_string()
            .then(|v| Ok(split_commas_value(&v)))
            .end()?
            .prototype("scalar")?
            .end()
            .end()
            .end()
            .end()
            .end()
            .end();
        Ok(())
    }
}
