//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\LoginLinkFactory.php:
//! the `login_link` firewall key (`security.authenticator.login_link.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/LoginLinkFactory.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::authenticator_factory_interface::Authenticators;
use super::{AbstractFactory, AuthenticatorFactoryInterface};
use crate::dependency_injection::security_extension::{get, load_service_file, ref_value, string};
use crate::php::isset;

/// `class LoginLinkFactory extends AbstractFactory`.
#[derive(Debug, Clone, Default)]
pub struct LoginLinkFactory {
    parent: AbstractFactory,
}

impl LoginLinkFactory {
    /// `LoginLinkFactory::PRIORITY`.
    pub const PRIORITY: i64 = -20;

    /// `new LoginLinkFactory()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AuthenticatorFactoryInterface for LoginLinkFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "login-link"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        let builder = node.children();
        builder
            .scalar_node("check_route")?
            .is_required()?
            .info("Route that will validate the login link - e.g. \"app_login_link_verify\".");
        builder
            .scalar_node("check_post_only")?
            .default_false()?
            .info("If true, only HTTP POST requests to \"check_route\" will be handled by the authenticator.");
        builder
            .array_node("signature_properties", Some("signature_property"))?
            .is_required()?
            .requires_at_least_one_element()
            .info("An array of properties on your User that are used to sign the link. If any of these change, all existing links will become invalid.")
            .example(Value::Array(php_array!["email", "password"]))?
            .prototype("scalar")?;
        builder
            .integer_node("lifetime")?
            .default_value(Value::Int(600))?
            .info("The lifetime of the login link in seconds.");
        builder.integer_node("max_uses")?.default_null()?.info(
            "Max number of times a login link can be used - null means unlimited within lifetime.",
        );
        builder
            .scalar_node("used_link_cache")?
            .resolves_at_compile_time(true)
            .info("Cache service id used to expired links of max_uses is set.");
        builder.scalar_node("success_handler")?.resolves_at_compile_time(true).info(
            "A service id that implements Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface.",
        );
        builder.scalar_node("failure_handler")?.resolves_at_compile_time(true).info(
            "A service id that implements Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface.",
        );
        builder
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .info("The user provider to load users from.");
        builder
            .array_node("secret", None)?
            .info("Secret used to sign the links. List several to rotate it: the first one signs, all of them verify.")
            .accept_and_wrap(&[ExprType::String], None)?
            .requires_at_least_one_element()
            .perform_no_deep_merging()
            .default_value(Value::Array(php_array!["%kernel.secret%"]))?
            .scalar_prototype()?
            .cannot_be_empty()?;

        for (name, default) in self.parent.handler_options().iter() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            if let Value::Bool(_) = default {
                builder
                    .boolean_node(&name)?
                    .default_value(default.clone())?;
            } else {
                builder.scalar_node(&name)?.default_value(default.clone())?;
            }
        }
        Ok(())
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.get_key();
        if !container.has_definition("security.authenticator.login_link") {
            load_service_file(container, "security_authenticator_login_link.php")?;
        }

        let mut config = config.clone();
        if !get(&config, "max_uses").is_null() && !isset(&config, "used_link_cache") {
            config.insert(
                "used_link_cache",
                Value::from("security.authenticator.cache.expired_links"),
            );
            let default_cache_definition =
                container.get_definition("security.authenticator.cache.expired_links")?;
            if !default_cache_definition.has_tag("cache.pool") {
                default_cache_definition.add_tag("cache.pool", PhpArray::new());
            }
        }

        let expired_storage_id = if isset(&config, "used_link_cache") {
            let id = format!("security.authenticator.expired_login_link_storage.{firewall_name}");
            let storage = container.set_definition(
                &id,
                Definition::child("security.authenticator.expired_login_link_storage"),
            )?;
            storage.replace_argument(0, ref_value(&string(get(&config, "used_link_cache"))))?;
            storage.replace_argument(1, get(&config, "lifetime").clone())?;
            Some(id)
        } else {
            None
        };

        let signature_hasher_id =
            format!("security.authenticator.login_link_signature_hasher.{firewall_name}");
        let has_several_user_providers = container.has_definition("security.user_providers");
        let hasher = container.set_definition(
            &signature_hasher_id,
            Definition::child("security.authenticator.abstract_login_link_signature_hasher"),
        )?;
        hasher.replace_argument(1, get(&config, "signature_properties").clone())?;
        hasher.replace_argument(2, get(&config, "secret").clone())?;
        hasher.replace_argument(
            3,
            expired_storage_id.as_deref().map_or(Value::Null, ref_value),
        )?;
        hasher.replace_argument(4, get(&config, "max_uses").clone())?;
        if has_several_user_providers {
            hasher.set_argument(
                "$purpose",
                format!("login_link:{}", user_provider_id.unwrap_or_default()),
            );
        }

        let linker_id = format!("security.authenticator.login_link_handler.{firewall_name}");
        let linker_options = php_array![
            "route_name" => get(&config, "check_route").clone(),
            "lifetime" => get(&config, "lifetime").clone(),
        ];
        let linker = container.set_definition(
            &linker_id,
            Definition::child("security.authenticator.abstract_login_link_handler"),
        )?;
        linker.replace_argument(1, ref_value(user_provider_id.unwrap_or_default()))?;
        linker.replace_argument(2, ref_value(&signature_hasher_id))?;
        linker.replace_argument(3, Value::Array(linker_options))?;
        linker.add_tag(
            "security.authenticator.login_linker",
            php_array!["firewall" => firewall_name],
        );

        let authenticator_id = format!("security.authenticator.login_link.{firewall_name}");
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.login_link"),
        )?;
        let success_handler = self.parent.create_authentication_success_handler(
            key,
            container,
            firewall_name,
            &config,
        )?;
        let failure_handler = self.parent.create_authentication_failure_handler(
            key,
            container,
            firewall_name,
            &config,
        )?;
        authenticator.replace_argument(0, ref_value(&linker_id))?;
        authenticator.replace_argument(2, ref_value(&success_handler))?;
        authenticator.replace_argument(3, ref_value(&failure_handler))?;
        authenticator.replace_argument(
            4,
            Value::Array(php_array![
                "check_route" => get(&config, "check_route").clone(),
                "check_post_only" => get(&config, "check_post_only").clone(),
            ]),
        )?;

        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }
}
