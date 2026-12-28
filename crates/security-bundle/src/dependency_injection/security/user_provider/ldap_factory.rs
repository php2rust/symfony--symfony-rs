//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\UserProvider\LdapFactory.php:
//! the `ldap` user provider (`security.user.provider.ldap` child
//! definitions).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/UserProvider/LdapFactory.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::UserProviderFactoryInterface;
use crate::dependency_injection::security_extension::{get, ref_value, string};
use crate::php::split_commas_value;

/// `class LdapFactory implements UserProviderFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LdapFactory;

impl UserProviderFactoryInterface for LdapFactory {
    fn create(&self, container: &mut ContainerBuilder, id: &str, config: &PhpArray) -> Result<()> {
        let role_fetcher = get(config, "role_fetcher");
        let definition =
            container.set_definition(id, Definition::child("security.user.provider.ldap"))?;
        definition.replace_argument(0, ref_value(&string(get(config, "service"))))?;
        definition.replace_argument(1, get(config, "base_dn").clone())?;
        definition.replace_argument(2, get(config, "search_dn").clone())?;
        definition.replace_argument(3, get(config, "search_password").clone())?;
        definition.replace_argument(
            4,
            if role_fetcher.is_truthy() {
                ref_value(&string(role_fetcher))
            } else {
                get(config, "default_roles").clone()
            },
        )?;
        definition.replace_argument(5, get(config, "uid_key").clone())?;
        definition.replace_argument(6, get(config, "filter").clone())?;
        definition.replace_argument(7, get(config, "password_attribute").clone())?;
        definition.replace_argument(8, get(config, "extra_fields").clone())?;
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "ldap"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        let children = node.children();
        children
            .scalar_node("service")?
            .resolves_at_compile_time(true)
            .is_required()?
            .cannot_be_empty()?
            .example(Value::from("ldap"))?;
        children
            .scalar_node("base_dn")?
            .is_required()?
            .cannot_be_empty()?;
        children.scalar_node("search_dn")?.default_null()?;
        children.scalar_node("search_password")?.default_null()?;
        children
            .array_node("extra_fields", Some("extra_field"))?
            .prototype("scalar")?;
        let default_roles = children.array_node("default_roles", Some("default_role"))?;
        default_roles
            .before_normalization()
            .if_string()
            .then(|v| Ok(split_commas_value(&v)))
            .end()?;
        default_roles
            .requires_at_least_one_element()
            .prototype("scalar")?;
        children
            .scalar_node("role_fetcher")?
            .resolves_at_compile_time(true)
            .default_null()?;
        children
            .scalar_node("uid_key")?
            .default_value(Value::from("sAMAccountName"))?;
        children
            .scalar_node("filter")?
            .default_value(Value::from("({uid_key}={user_identifier})"))?;
        children.scalar_node("password_attribute")?.default_null()?;
        Ok(())
    }
}
