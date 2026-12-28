//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\RememberMeFactory.php:
//! the `remember_me` firewall key (`security.authenticator.remember_me.<firewall>`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/RememberMeFactory.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

use super::AuthenticatorFactoryInterface;
use super::authenticator_factory_interface::Authenticators;
use crate::dependency_injection::security_extension::{
    get, invalid_configuration, load_service_file, ref_value, string,
};
use crate::php::isset;
use crate::remember_me::DecoratedRememberMeHandler;

/// `DecoratedRememberMeHandler::class`.
const DECORATED_REMEMBER_ME_HANDLER: &str = DecoratedRememberMeHandler::CLASS;

/// `DoctrineTokenProvider::class`.
const DOCTRINE_TOKEN_PROVIDER: &str =
    "Symfony\\Bridge\\Doctrine\\Security\\RememberMe\\DoctrineTokenProvider";

/// `CacheTokenVerifier::class`.
const CACHE_TOKEN_VERIFIER: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\RememberMe\\CacheTokenVerifier";

/// `Cookie::SAMESITE_*`.
const SAMESITE_LAX: &str = "lax";
const SAMESITE_STRICT: &str = "strict";
const SAMESITE_NONE: &str = "none";

/// `class RememberMeFactory implements AuthenticatorFactoryInterface,
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct RememberMeFactory {
    /// `$options`: `prepend()` changes `secure` and `samesite`.
    options: Mutex<PhpArray>,
}

impl RememberMeFactory {
    /// `RememberMeFactory::PRIORITY`.
    pub const PRIORITY: i64 = -50;

    /// `new RememberMeFactory()`.
    pub fn new() -> Self {
        Self {
            options: Mutex::new(php_array![
                "name" => "REMEMBERME",
                "lifetime" => Value::Int(31_536_000),
                "path" => "/",
                "domain" => Value::Null,
                "secure" => "auto",
                "httponly" => true,
                "samesite" => SAMESITE_LAX,
                "always_remember_me" => false,
                "remember_me_parameter" => "_remember_me",
            ]),
        }
    }

    fn options(&self) -> MutexGuard<'_, PhpArray> {
        self.options.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `createTokenProvider($container, $firewallName, $config)`.
    fn create_token_provider(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
    ) -> Result<String> {
        let mut token_provider_id = Some(get(config, "service"))
            .filter(|v| v.is_truthy())
            .map(string);

        let doctrine = get(config, "doctrine")
            .as_array()
            .cloned()
            .unwrap_or_default();
        if get(&doctrine, "enabled").is_truthy() {
            let connection_id = if get(&doctrine, "connection").is_null() {
                "database_connection".to_owned()
            } else {
                format!(
                    "doctrine.dbal.{}_connection",
                    string(get(&doctrine, "connection"))
                )
            };
            let id = format!("security.remember_me.doctrine_token_provider.{firewall_name}");
            container
                .register(&id, Some(DOCTRINE_TOKEN_PROVIDER))?
                .add_argument(ref_value(&connection_id));
            token_provider_id = Some(id);
        }

        token_provider_id.ok_or_else(|| {
            invalid_configuration(format!(
                "No token provider was set for firewall \"{firewall_name}\". Either configure a service ID or set \"remember_me.token_provider.doctrine\" to true."
            ))
        })
    }

    /// `createTokenVerifier($container, $firewallName, $serviceId)`.
    fn create_token_verifier(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        service_id: &Value,
    ) -> Result<Value> {
        if service_id.is_truthy() {
            return Ok(ref_value(&string(service_id)));
        }

        let token_verifier_id = format!("security.remember_me.token_verifier.{firewall_name}");
        container
            .register(&token_verifier_id, Some(CACHE_TOKEN_VERIFIER))?
            .add_argument(Value::from(Reference::with_behavior(
                "cache.security_token_verifier",
                InvalidBehavior::Null,
            )))
            .add_argument(Value::Int(60))
            .add_argument(format!("rememberme-{firewall_name}-stale-"));

        Ok(Value::from(Reference::with_behavior(
            token_verifier_id,
            InvalidBehavior::Null,
        )))
    }
}

impl Default for RememberMeFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthenticatorFactoryInterface for RememberMeFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "remember-me"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        let builder = node.children();
        builder
            .array_node("secret", None)?
            .info("Secret used to sign the cookies. List several to rotate it: the first one signs, all of them verify.")
            .accept_and_wrap(&[ExprType::String], None)?
            .requires_at_least_one_element()
            .perform_no_deep_merging()
            .default_value(Value::Array(php_array!["%kernel.secret%"]))?
            .scalar_prototype()?
            .cannot_be_empty()?;
        builder
            .scalar_node("service")?
            .resolves_at_compile_time(true);
        builder
            .array_node("user_providers", Some("user_provider"))?
            .resolves_at_compile_time(true)
            .accept_and_wrap(&[ExprType::String], None)?
            .prototype("scalar")?;
        builder.boolean_node("catch_exceptions")?.default_true()?;
        builder
            .array_node("signature_properties", Some("signature_property"))?
            .requires_at_least_one_element()
            .info("An array of properties on your User. All existing cookies become invalid when one of them changes. Defaults to [\"password\"], which a \"token_provider\" skips when the user class does not expose it. A property listed here explicitly must exist on the user class. Cannot be combined with a custom \"service\".")
            .example(Value::Array(php_array!["email", "password"]))?
            .prototype("scalar")?;
        let token_provider = builder
            .array_node("token_provider", None)?
            .accept_and_wrap(&[ExprType::String], Some(b"service"))?
            .children();
        token_provider
            .scalar_node("service")?
            .resolves_at_compile_time(true)
            .info("The service ID of a custom remember-me token provider.");
        token_provider
            .array_node("doctrine", None)?
            .can_be_enabled(None)?
            .children()
            .scalar_node("connection")?
            .resolves_at_compile_time(true)
            .default_null()?;
        builder
            .scalar_node("token_verifier")?
            .resolves_at_compile_time(true)
            .info("The service ID of a custom rememberme token verifier.");

        for (name, value) in self.options().iter() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            match (name.as_str(), value) {
                ("secure", _) => {
                    builder
                        .enum_node(&name)?
                        .resolves_at_compile_time(true)
                        .values(vec![Value::Bool(true), Value::Bool(false), Value::from("auto")])?
                        .info("Defaults to the value of \"framework.session.cookie_secure\", or to \"auto\".");
                }
                ("samesite", _) => {
                    builder
                        .enum_node(&name)?
                        .values(vec![
                            Value::Null,
                            Value::from(SAMESITE_LAX),
                            Value::from(SAMESITE_STRICT),
                            Value::from(SAMESITE_NONE),
                        ])?
                        .info("Defaults to the value of \"framework.session.cookie_samesite\", or to \"lax\".");
                }
                (_, Value::Bool(_)) => {
                    builder.boolean_node(&name)?.default_value(value.clone())?;
                }
                (_, Value::Int(_)) => {
                    builder.integer_node(&name)?.default_value(value.clone())?;
                }
                _ => {
                    builder.scalar_node(&name)?.default_value(value.clone())?;
                }
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        if !container.has_definition("security.authenticator.remember_me") {
            load_service_file(container, "security_authenticator_remember_me.php")?;
        }

        let options = self.options().clone();
        let mut config = config.clone();
        if get(&config, "secure").is_null() {
            config.insert("secure", get(&options, "secure").clone());
        }
        if !config.contains_key(&Key::from("samesite")) {
            config.insert("samesite", get(&options, "samesite").clone());
        }
        if matches!(get(&config, "secure"), Value::String(s) if s.as_bytes() == b"auto") {
            config.insert("secure", Value::Null);
        }

        // create remember me handler (which manage the remember-me cookies)
        let remember_me_handler_id =
            format!("security.authenticator.remember_me_handler.{firewall_name}");
        if isset(&config, "service") && isset(&config, "token_provider") {
            return Err(invalid_configuration(format!(
                "You cannot use both \"service\" and \"token_provider\" in \"security.firewalls.{firewall_name}.remember_me\"."
            )));
        }
        let signature_properties = get(&config, "signature_properties").clone();
        if isset(&config, "service") && signature_properties.is_truthy() {
            return Err(invalid_configuration(format!(
                "You cannot use both \"service\" and \"signature_properties\" in \"security.firewalls.{firewall_name}.remember_me\" because the custom handler signs the cookies itself and the option would have no effect."
            )));
        }

        // a definition when there are several user providers, an alias of the only one otherwise
        let bound_user_provider = container
            .has_definition("security.user_providers")
            .then(|| user_provider_id.unwrap_or_default());
        let mut cookie_options = PhpArray::new();
        for (key, value) in config.iter().filter(|(key, _)| options.contains_key(key)) {
            cookie_options.insert(key.clone(), value.clone());
        }
        let user_provider = ref_value(user_provider_id.unwrap_or_default());
        let firewall_tag = php_array!["firewall" => firewall_name];
        if isset(&config, "service") {
            container
                .register(&remember_me_handler_id, Some(DECORATED_REMEMBER_ME_HANDLER))?
                .add_argument(ref_value(&string(get(&config, "service"))))
                .add_argument(Value::Array(cookie_options))
                .add_tag("security.remember_me_handler", firewall_tag);
        } else if isset(&config, "token_provider") {
            let token_provider = get(&config, "token_provider")
                .as_array()
                .cloned()
                .unwrap_or_default();
            let token_provider_id =
                Self::create_token_provider(container, firewall_name, &token_provider)?;
            let token_verifier = Self::create_token_verifier(
                container,
                firewall_name,
                get(&config, "token_verifier"),
            )?;
            let handler = container.set_definition(
                &remember_me_handler_id,
                Definition::child("security.authenticator.persistent_remember_me_handler"),
            )?;
            handler.replace_argument(0, ref_value(&token_provider_id))?;
            handler.replace_argument(1, user_provider)?;
            handler.replace_argument(3, Value::Array(config.clone()))?;
            handler.replace_argument(5, token_verifier)?;
            handler.replace_argument(
                6,
                if signature_properties.is_truthy() {
                    signature_properties
                } else {
                    Value::Null
                },
            )?;
            handler.replace_argument(8, bound_user_provider.map_or(Value::Null, Value::from))?;
            handler.add_tag("security.remember_me_handler", firewall_tag);
        } else {
            let signature_hasher_id =
                format!("security.authenticator.remember_me_signature_hasher.{firewall_name}");
            let hasher = container.set_definition(
                &signature_hasher_id,
                Definition::child("security.authenticator.remember_me_signature_hasher"),
            )?;
            hasher.replace_argument(
                1,
                if signature_properties.is_truthy() {
                    signature_properties
                } else {
                    Value::Array(php_array!["password"])
                },
            )?;
            hasher.replace_argument(2, get(&config, "secret").clone())?;
            if let Some(user_provider_id) = bound_user_provider {
                hasher.set_argument("$purpose", format!("remember_me:{user_provider_id}"));
            }
            let handler = container.set_definition(
                &remember_me_handler_id,
                Definition::child("security.authenticator.signature_remember_me_handler"),
            )?;
            handler.replace_argument(0, ref_value(&signature_hasher_id))?;
            handler.replace_argument(1, user_provider)?;
            handler.replace_argument(3, Value::Array(config.clone()))?;
            handler.add_tag("security.remember_me_handler", firewall_tag);
        }

        let dispatcher_tag =
            php_array!["dispatcher" => format!("security.event_dispatcher.{firewall_name}")];

        // create check remember me conditions listener (which checks if a remember-me cookie is supported and requested)
        let mut conditions = PhpArray::new();
        for (key, value) in config.iter() {
            if matches!(
                key.bytes().as_ref(),
                b"always_remember_me" | b"remember_me_parameter"
            ) {
                conditions.insert(key.clone(), value.clone());
            }
        }
        let conditions_listener_id =
            format!("security.listener.check_remember_me_conditions.{firewall_name}");
        container
            .set_definition(
                &conditions_listener_id,
                Definition::child("security.listener.check_remember_me_conditions"),
            )?
            .replace_argument(0, Value::Array(conditions))?
            .add_tag("kernel.event_subscriber", dispatcher_tag.clone());

        // create remember me listener (which executes the remember me services for other authenticators and logout)
        let listener_id = format!("security.listener.remember_me.{firewall_name}");
        container
            .set_definition(
                &listener_id,
                Definition::child("security.listener.remember_me"),
            )?
            .replace_argument(0, ref_value(&remember_me_handler_id))?
            .add_tag("kernel.event_subscriber", dispatcher_tag);

        // create remember me authenticator (which re-authenticates the user based on the remember-me cookie)
        let authenticator_id = format!("security.authenticator.remember_me.{firewall_name}");
        let name = match get(&config, "name") {
            Value::Null => get(&options, "name").clone(),
            name => name.clone(),
        };
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.remember_me"),
        )?;
        authenticator.replace_argument(0, ref_value(&remember_me_handler_id))?;
        authenticator.replace_argument(2, name)?;

        Ok(Authenticators::One(authenticator_id))
    }

    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.get_extensions().contains_key("framework") {
            return Ok(());
        }

        for config in container.get_extension_config("framework") {
            if let Value::Array(config) = &config
                && let Value::Array(session) = get(config, "session")
            {
                let mut options = self.options();
                let secure = match get(session, "cookie_secure") {
                    Value::Null => get(&options, "secure").clone(),
                    secure => secure.clone(),
                };
                let samesite = if session.contains_key(&Key::from("cookie_samesite")) {
                    get(session, "cookie_samesite").clone()
                } else {
                    get(&options, "samesite").clone()
                };
                options.insert("secure", secure);
                options.insert("samesite", samesite);
            }
        }
        Ok(())
    }
}
