//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\AbstractFactory.php:
//! the options, configuration and success/failure handlers shared by the
//! login form factories.
//!
//! A factory that `extends AbstractFactory` holds one and returns `true`
//! from `is_abstract_factory()`. The methods that call `getKey()` take
//! the key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/AbstractFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use crate::dependency_injection::security_extension::ref_value;

/// `abstract class AbstractFactory`: its `$options`,
/// `$defaultSuccessHandlerOptions` and `$defaultFailureHandlerOptions`.
#[derive(Debug, Clone)]
pub struct AbstractFactory {
    options: PhpArray,
    default_success_handler_options: PhpArray,
    default_failure_handler_options: PhpArray,
}

impl Default for AbstractFactory {
    fn default() -> Self {
        Self {
            options: php_array![
                "check_path" => "/login_check",
                "use_forward" => false,
                "login_path" => "/login",
            ],
            default_success_handler_options: php_array![
                "always_use_default_target_path" => false,
                "default_target_path" => "/",
                "login_path" => "/login",
                "target_path_parameter" => "_target_path",
                "use_referer" => false,
            ],
            default_failure_handler_options: php_array![
                "failure_path" => Value::Null,
                "failure_forward" => false,
                "login_path" => "/login",
                "failure_path_parameter" => "_failure_path",
                "use_referer" => false,
                "always_use_default_target_path" => false,
            ],
        }
    }
}

/// `array_intersect_key($array, $keys)`.
fn intersect_key(array: &PhpArray, keys: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        if keys.contains_key(key) {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// `isset($config[$key])`.
fn configured(config: &PhpArray, key: &str) -> Option<String> {
    match config.get(&Key::from(key)) {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

impl AbstractFactory {
    /// A factory that empties `$options` and the default handler options
    /// in its constructor (`AccessTokenFactory`).
    pub fn empty() -> Self {
        Self {
            options: PhpArray::new(),
            default_success_handler_options: PhpArray::new(),
            default_failure_handler_options: PhpArray::new(),
        }
    }

    /// `$this->defaultFailureHandlerOptions = []` and
    /// `$this->defaultSuccessHandlerOptions = []` (`JsonLoginFactory`).
    pub fn clear_handler_options(&mut self) {
        self.default_success_handler_options = PhpArray::new();
        self.default_failure_handler_options = PhpArray::new();
    }

    /// `$options`.
    pub const fn options(&self) -> &PhpArray {
        &self.options
    }

    /// `array_merge($defaultSuccessHandlerOptions, $defaultFailureHandlerOptions)`.
    pub fn handler_options(&self) -> PhpArray {
        let mut merged = self.default_success_handler_options.clone();
        for (key, value) in self.default_failure_handler_options.iter() {
            merged.insert(key.clone(), value.clone());
        }
        merged
    }

    /// `addOption($name, $default)`.
    pub fn add_option(&mut self, name: &str, default: impl Into<Value>) {
        self.options.insert(name, default.into());
    }

    /// `addConfiguration($node)`.
    ///
    /// # Errors
    ///
    /// A configuration builder error.
    pub fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        let builder = node.children();

        builder
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .end()
            .boolean_node("remember_me")?
            .default_true()?
            .set_deprecated("symfony/security-bundle", "8.2", "Setting the \"%path%.%node%\" configuration option has no effect and is deprecated. It will be removed in Symfony 9.0.")
            .end()
            .scalar_node("success_handler")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("failure_handler")?
            .resolves_at_compile_time(true)
            .end();

        let mut defaults = self.options.clone();
        for options in [
            &self.default_success_handler_options,
            &self.default_failure_handler_options,
        ] {
            for (key, value) in options.iter() {
                defaults.insert(key.clone(), value.clone());
            }
        }
        for (name, default) in defaults.iter() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            if let Value::Bool(_) = default {
                builder
                    .boolean_node(&name)?
                    .resolves_at_compile_time("use_forward" == name)
                    .default_value(default.clone())?;
            } else {
                builder
                    .scalar_node(&name)?
                    .resolves_at_compile_time("check_path" == name)
                    .default_value(default.clone())?;
            }
        }
        Ok(())
    }

    /// `createAuthenticationSuccessHandler($container, $id, $config)`.
    ///
    /// # Errors
    ///
    /// A container error.
    pub fn create_authentication_success_handler(
        &self,
        key: &str,
        container: &mut ContainerBuilder,
        id: &str,
        config: &PhpArray,
    ) -> Result<String> {
        let success_handler_id = Self::get_success_handler_id(key, id);
        let options = intersect_key(config, &self.default_success_handler_options);

        if let Some(success_handler) = configured(config, "success_handler") {
            let definition = container.set_definition(
                &success_handler_id,
                Definition::child("security.authentication.custom_success_handler"),
            )?;
            definition.replace_argument(0, ref_value(&success_handler))?;
            definition.replace_argument(1, Value::Array(options))?;
            definition.replace_argument(2, Value::from(id))?;
        } else {
            let definition = container.set_definition(
                &success_handler_id,
                Definition::child("security.authentication.success_handler"),
            )?;
            definition.add_method_call("setOptions", php_array![options], false)?;
            definition.add_method_call("setFirewallName", php_array![id], false)?;
        }

        Ok(success_handler_id)
    }

    /// `createAuthenticationFailureHandler($container, $id, $config)`.
    ///
    /// # Errors
    ///
    /// A container error.
    pub fn create_authentication_failure_handler(
        &self,
        key: &str,
        container: &mut ContainerBuilder,
        id: &str,
        config: &PhpArray,
    ) -> Result<String> {
        let firewall_name = id;
        let id = Self::get_failure_handler_id(key, id);
        let options = intersect_key(config, &self.default_failure_handler_options);

        if let Some(failure_handler) = configured(config, "failure_handler") {
            let definition = container.set_definition(
                &id,
                Definition::child("security.authentication.custom_failure_handler"),
            )?;
            definition.replace_argument(0, ref_value(&failure_handler))?;
            definition.replace_argument(1, Value::Array(options))?;
        } else {
            let definition = container.set_definition(
                &id,
                Definition::child("security.authentication.failure_handler"),
            )?;
            definition.add_method_call("setOptions", php_array![options], false)?;
            definition.replace_argument(4, Value::from(firewall_name))?;
        }

        Ok(id)
    }

    /// `getSuccessHandlerId($id)`.
    pub fn get_success_handler_id(key: &str, id: &str) -> String {
        format!(
            "security.authentication.success_handler.{id}.{}",
            key.replace('-', "_")
        )
    }

    /// `getFailureHandlerId($id)`.
    pub fn get_failure_handler_id(key: &str, id: &str) -> String {
        format!(
            "security.authentication.failure_handler.{id}.{}",
            key.replace('-', "_")
        )
    }
}
