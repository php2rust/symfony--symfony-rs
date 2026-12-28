//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\LdapFactoryTrait.php:
//! the `-ldap` variant of an authenticator factory. The variant decorates
//! the authenticator of its parent factory with an `LdapAuthenticator` and
//! adds a `CheckLdapCredentialsListener` to the firewall.
//!
//! PHP's `use LdapFactoryTrait` in a subclass of the parent factory is a
//! wrapper here: `LdapVariant<F>` holds the parent factory and gives each
//! call that the trait does not change to it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/LdapFactoryTrait.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::{AuthenticatorFactoryInterface, Authenticators};
use crate::dependency_injection::security_extension::invalid_configuration;

/// `CheckLdapCredentialsListener::class`.
const CHECK_LDAP_CREDENTIALS_LISTENER: &str =
    "Symfony\\Component\\Ldap\\Security\\CheckLdapCredentialsListener";
/// `LdapAuthenticator::class`.
const LDAP_AUTHENTICATOR: &str = "Symfony\\Component\\Ldap\\Security\\LdapAuthenticator";

/// `LdapUserProvider::class`.
const LDAP_USER_PROVIDER: &str = "Symfony\\Component\\Ldap\\Security\\LdapUserProvider";
/// `LdapUser::class`.
const LDAP_USER: &str = "Symfony\\Component\\Ldap\\Security\\LdapUser";
/// `ChainUserProvider::class`.
const CHAIN_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider";

/// A parent factory with `use LdapFactoryTrait`.
#[derive(Debug, Clone)]
pub struct LdapVariant<F> {
    parent: F,
    /// `parent::getKey().'-ldap'`.
    key: String,
}

impl<F: AuthenticatorFactoryInterface> LdapVariant<F> {
    /// The `-ldap` variant of `parent`.
    pub fn new(parent: F) -> Self {
        let key = format!("{}-ldap", parent.get_key());
        Self { parent, key }
    }

    /// The `addConfiguration()` of the LDAP factories: the parent's nodes,
    /// then the LDAP ones.
    fn add_ldap_configuration(node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        node.children()
            .scalar_node("service")?
            .resolves_at_compile_time(true)
            .default_value(Value::from("ldap"))?
            .end()
            .scalar_node("dn_string")?
            .default_value(Value::from("{user_identifier}"))?
            .end()
            .scalar_node("query_string")?
            .end()
            .scalar_node("search_dn")?
            .default_value(Value::from(""))?
            .end()
            .scalar_node("search_password")?
            .default_value(Value::from(""))?
            .end()
            .boolean_node("ldap_users_only")?
            .resolves_at_compile_time(true)
            .default_false()?
            .info("Only bind users of class \"Symfony\\Component\\Ldap\\Security\\LdapUser\" against the LDAP server, and leave any other user to the regular password checker.")
            .end();
        Ok(())
    }
}

/// `providesLdapUsers($container, $userProviderId)`: `None` when a
/// provider class cannot be determined, so a setup we cannot read is
/// never rejected.
fn provides_ldap_users(
    container: &ContainerBuilder,
    user_provider_id: &str,
) -> Result<Option<bool>> {
    if !container.has_definition(user_provider_id) {
        return Ok(None);
    }
    let Some(class) = resolve_class(container, user_provider_id)? else {
        return Ok(None);
    };

    if container.class_registry().is_a(&class, LDAP_USER_PROVIDER) {
        return Ok(Some(true));
    }

    if !container.class_registry().is_a(&class, CHAIN_USER_PROVIDER) {
        return Ok(Some(false));
    }

    let arguments = container.find_definition(user_provider_id)?.arguments();
    let Some(legs) = arguments
        .get(&Key::Int(0))
        .and_then(IteratorArgument::from_value)
    else {
        return Ok(None);
    };

    let mut unknown = false;
    for (_, leg) in legs.values().iter() {
        let Some(leg) = Reference::from_value(leg) else {
            return Ok(None);
        };

        match provides_ldap_users(container, leg.id())? {
            Some(true) => return Ok(Some(true)),
            Some(false) => {}
            None => unknown = true,
        }
    }

    Ok(if unknown { None } else { Some(false) })
}

/// `resolveClass($container, $id)`: user providers are child definitions,
/// whose class only gets resolved by a later pass.
fn resolve_class(container: &ContainerBuilder, id: &str) -> Result<Option<String>> {
    let mut id = id.to_owned();
    loop {
        let definition = container.find_definition(&id)?;

        if let Some(class) = definition.class().filter(|class| !class.is_empty()) {
            return Ok(Some(class));
        }

        match definition.parent() {
            Some(parent) if container.has_definition(&parent) => id = parent,
            _ => return Ok(None),
        }
    }
}

/// `$config[$name]`, with `null` for a missing key.
fn config_value(config: &PhpArray, name: &str) -> Value {
    config.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

impl<F: AuthenticatorFactoryInterface> AuthenticatorFactoryInterface for LdapVariant<F> {
    fn get_priority(&self) -> i64 {
        self.parent.get_priority()
    }

    fn get_key(&self) -> &str {
        &self.key
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(builder)?;
        Self::add_ldap_configuration(builder)
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.key.replace('-', "_");
        let previous = container.get_definitions().clone();
        let Authenticators::One(authenticator_id) =
            self.parent
                .create_authenticator(container, firewall_name, config, user_provider_id)?
        else {
            return Err(invalid_configuration(format!(
                "The \"{}\" factory must create one authenticator.",
                self.parent.get_key()
            )));
        };

        // the parent factory registers its authenticator under the id its non-LDAP variant uses as
        // well, so move the decorated one aside and hand the id back, to let both variants be
        // configured on the same firewall
        let decorated_id = format!("security.authenticator.{key}.{firewall_name}.inner");
        let decorated = container.get_definition(&authenticator_id)?;
        container.set_definition(&decorated_id, decorated)?;
        container.remove_definition(&authenticator_id);

        if let Some(definition) = previous.get(&authenticator_id) {
            container.set_definition(&authenticator_id, definition.clone())?;
        }

        let ldap_users_only = config_value(config, "ldap_users_only").is_truthy();
        if ldap_users_only
            && provides_ldap_users(container, user_provider_id.unwrap_or_default())? == Some(false)
        {
            return Err(invalid_configuration(format!(
                "Using \"ldap_users_only\" on the \"{firewall_name}\" firewall requires a user provider that returns \"{LDAP_USER}\" instances, but none of the providers it uses does."
            )));
        }

        container
            .set_definition(
                &format!("security.listener.{key}.{firewall_name}"),
                Definition::new(Some(CHECK_LDAP_CREDENTIALS_LISTENER), PhpArray::new()),
            )?
            .add_tag(
                "kernel.event_subscriber",
                php_array!["dispatcher" => format!("security.event_dispatcher.{firewall_name}")],
            )
            .add_argument(Reference::new("security.ldap_locator"));

        let ldap_authenticator_id = format!("security.authenticator.{key}.{firewall_name}");
        let definition = container.set_definition(
            &ldap_authenticator_id,
            Definition::new(Some(LDAP_AUTHENTICATOR), PhpArray::new()),
        )?;
        definition.set_arguments(php_array![
            Value::from(Reference::new(&decorated_id)),
            config_value(config, "service"),
            config_value(config, "dn_string"),
            config_value(config, "search_dn"),
            config_value(config, "search_password"),
        ]);

        let query_string = config_value(config, "query_string");
        if query_string.is_truthy() {
            let empty =
                |name: &str| matches!(config_value(config, name), Value::String(s) if s.is_empty());
            if empty("search_dn") || empty("search_password") {
                return Err(invalid_configuration(
                    "Using the \"query_string\" config without using a \"search_dn\" and a \"search_password\" is not supported.",
                ));
            }
            definition.add_argument(query_string);
        }

        if ldap_users_only {
            definition.set_argument("$ldapUsersOnly", Value::Bool(true));
        }

        Ok(Authenticators::One(ldap_authenticator_id))
    }

    fn configure_firewall(&self, firewall: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.configure_firewall(firewall)
    }

    fn is_abstract_factory(&self) -> bool {
        self.parent.is_abstract_factory()
    }

    fn is_stateless(&self) -> bool {
        self.parent.is_stateless()
    }

    fn create_listeners(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
    ) -> Option<Result<Vec<String>>> {
        self.parent
            .create_listeners(container, firewall_name, config)
    }

    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        self.parent.prepend(container)
    }
}
