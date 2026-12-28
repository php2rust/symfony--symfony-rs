//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\LoginThrottlingFactory.php:
//! the `login_throttling` firewall key (the login rate limiters and the
//! `security.listener.login_throttling.<firewall>` listener).
//!
//! The Rate Limiter and Lock components are part of this port, so the
//! `class_exists()` checks are always true.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/LoginThrottlingFactory.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::reference::Parameter;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

use super::AuthenticatorFactoryInterface;
use super::authenticator_factory_interface::Authenticators;
use crate::dependency_injection::security_extension::{get, ref_value, string};
use crate::php::isset;

/// `RequestRateLimiterInterface::class`.
const REQUEST_RATE_LIMITER_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\RateLimiter\\RequestRateLimiterInterface";

/// `RateLimiterFactoryInterface::class`.
const RATE_LIMITER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface";

/// `CacheStorage::class`.
const CACHE_STORAGE: &str = "Symfony\\Component\\RateLimiter\\Storage\\CacheStorage";

/// `DefaultLoginRateLimiter::class`.
const DEFAULT_LOGIN_RATE_LIMITER: &str =
    "Symfony\\Component\\Security\\Http\\RateLimiter\\DefaultLoginRateLimiter";

/// `class LoginThrottlingFactory implements AuthenticatorFactoryInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoginThrottlingFactory;

impl LoginThrottlingFactory {
    /// `registerRateLimiter($container, $name, $limiterConfig)`.
    fn register_rate_limiter(
        container: &mut ContainerBuilder,
        name: &str,
        mut limiter_config: PhpArray,
    ) -> Result<()> {
        let limiter_id = format!("limiter.{name}");
        let limiter = container.set_definition(&limiter_id, Definition::child("limiter"))?;
        let lock_factory = get(&limiter_config, "lock_factory").clone();
        if !lock_factory.is_null() {
            limiter.replace_argument(2, ref_value(&string(&lock_factory)))?;
        }
        limiter_config.remove(&Key::from("lock_factory"));

        let storage_id = match get(&limiter_config, "storage_service") {
            Value::Null => {
                let storage_id = format!("limiter.storage.{name}");
                let cache_pool = string(get(&limiter_config, "cache_pool"));
                container
                    .register(&storage_id, Some(CACHE_STORAGE))?
                    .add_argument(ref_value(&cache_pool));
                storage_id
            }
            storage_id => string(storage_id),
        };
        limiter.replace_argument(1, ref_value(&storage_id))?;
        limiter_config.remove(&Key::from("storage_service"));
        limiter_config.remove(&Key::from("cache_pool"));

        limiter_config.insert("id", Value::from(name));
        limiter.replace_argument(0, Value::Array(limiter_config))?;
        container.register_alias_for_argument(
            &limiter_id,
            RATE_LIMITER_FACTORY_INTERFACE,
            Some(&format!("{name}.limiter")),
            Some(name),
        )?;
        Ok(())
    }
}

impl AuthenticatorFactoryInterface for LoginThrottlingFactory {
    fn get_priority(&self) -> i64 {
        // this factory doesn't register any authenticators, this priority doesn't matter
        0
    }

    fn get_key(&self) -> &'static str {
        "login_throttling"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        let children = builder.children();
        children
            .scalar_node("limiter")?
            .resolves_at_compile_time(true)
            .info(format!(
                "A service id implementing \"{REQUEST_RATE_LIMITER_INTERFACE}\"."
            ));
        children
            .integer_node("max_attempts")?
            .resolves_at_compile_time(true)
            .default_value(Value::Int(5))?;
        children
            .scalar_node("interval")?
            .default_value(Value::from("1 minute"))?;
        children
            .scalar_node("lock_factory")?
            .resolves_at_compile_time(true)
            .info("The service ID of the lock factory used by the login rate limiter (\"auto\" to use the default one when the Lock component is configured, or null to disable locking).")
            .default_value(Value::from("auto"))?;
        children
            .string_node("cache_pool")?
            .resolves_at_compile_time(true)
            .info("The cache pool to use for storing the limiter state")
            .default_value(Value::from("cache.rate_limiter"))?;
        children
            .string_node("storage_service")?
            .resolves_at_compile_time(true)
            .info("The service ID of a custom storage implementation, this precedes any configured \"cache_pool\"")
            .default_null()?;
        Ok(())
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        _user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let limiter = if isset(config, "limiter") {
            string(get(config, "limiter"))
        } else {
            let auto_lock = matches!(
                get(config, "lock_factory"),
                Value::String(s) if s.as_bytes() == b"auto"
            );
            let mut limiter_options = php_array![
                "policy" => "fixed_window",
                "limit" => get(config, "max_attempts").clone(),
                "interval" => get(config, "interval").clone(),
                "lock_factory" => if auto_lock { Value::Null } else { get(config, "lock_factory").clone() },
                "cache_pool" => get(config, "cache_pool").clone(),
                "storage_service" => get(config, "storage_service").clone(),
            ];
            let local_id = format!("_login_local_{firewall_name}");
            Self::register_rate_limiter(container, &local_id, limiter_options.clone())?;
            let max_attempts =
                php2rs_compatibility_tools::value::ops::to_int(get(config, "max_attempts"));
            limiter_options.insert("limit", Value::Int(5 * max_attempts));
            let global_id = format!("_login_global_{firewall_name}");
            Self::register_rate_limiter(container, &global_id, limiter_options)?;

            if auto_lock {
                // resolved when the container is compiled, so that the order in which extensions are loaded does not matter
                let lock_factory = Value::from(Reference::with_behavior(
                    "lock.factory",
                    InvalidBehavior::Null,
                ));
                container
                    .get_definition(&format!("limiter.{local_id}"))?
                    .replace_argument(2, lock_factory.clone())?;
                container
                    .get_definition(&format!("limiter.{global_id}"))?
                    .replace_argument(2, lock_factory)?;
            }

            let limiter = format!("security.login_throttling.{firewall_name}.limiter");
            container
                .register(&limiter, Some(DEFAULT_LOGIN_RATE_LIMITER))?
                .add_argument(ref_value(&format!("limiter.{global_id}")))
                .add_argument(ref_value(&format!("limiter.{local_id}")))
                .add_argument(Value::from(Parameter::new("container.build_hash")));
            limiter
        };

        container
            .set_definition(
                &format!("security.listener.login_throttling.{firewall_name}"),
                Definition::child("security.listener.login_throttling"),
            )?
            .replace_argument(1, ref_value(&limiter))?
            .replace_argument(2, Value::from(limiter.as_str()))?
            .add_tag(
                "kernel.event_subscriber",
                php_array!["dispatcher" => format!("security.event_dispatcher.{firewall_name}")],
            );

        Ok(Authenticators::Many(Vec::new()))
    }
}
