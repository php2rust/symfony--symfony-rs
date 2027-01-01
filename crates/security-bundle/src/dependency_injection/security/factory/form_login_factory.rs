//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\FormLoginFactory.php:
//! the `form_login` firewall key (`security.authenticator.form_login.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/FormLoginFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::authenticator_factory_interface::Authenticators;
use super::{AbstractFactory, AuthenticatorFactoryInterface};

/// `class FormLoginFactory extends AbstractFactory`.
#[derive(Debug, Clone)]
pub struct FormLoginFactory {
    parent: AbstractFactory,
}

impl FormLoginFactory {
    /// `FormLoginFactory::PRIORITY`.
    pub const PRIORITY: i64 = -30;

    /// `new FormLoginFactory()`.
    pub fn new() -> Self {
        let mut parent = AbstractFactory::default();
        parent.add_option("username_parameter", "_username");
        parent.add_option("password_parameter", "_password");
        parent.add_option("csrf_parameter", "_csrf_token");
        parent.add_option("csrf_token_id", "authenticate");
        parent.add_option("enable_csrf", false);
        parent.add_option("post_only", true);
        parent.add_option("form_only", false);
        Self { parent }
    }
}

impl Default for FormLoginFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthenticatorFactoryInterface for FormLoginFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "form-login"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(builder)
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.get_key();
        let authenticator_id = format!("security.authenticator.form_login.{firewall_name}");
        let mut options = PhpArray::new();
        for (name, value) in config.iter() {
            if self.parent.options().contains_key(name) {
                options.insert(name.clone(), value.clone());
            }
        }
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.form_login"),
        )?;
        let success_handler = self.parent.create_authentication_success_handler(
            key,
            container,
            firewall_name,
            config,
        )?;
        let failure_handler = self.parent.create_authentication_failure_handler(
            key,
            container,
            firewall_name,
            config,
        )?;
        let use_forward = options
            .get(&Key::from("use_forward"))
            .is_some_and(Value::is_truthy);
        authenticator.replace_argument(
            1,
            Value::from(Reference::new(user_provider_id.unwrap_or_default())),
        )?;
        authenticator.replace_argument(2, Value::from(Reference::new(&success_handler)))?;
        authenticator.replace_argument(3, Value::from(Reference::new(&failure_handler)))?;
        authenticator.replace_argument(4, Value::Array(options))?;

        if use_forward {
            authenticator.add_method_call(
                "setHttpKernel",
                php_array![Value::from(Reference::new("http_kernel"))],
                false,
            )?;
        }

        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }
}
