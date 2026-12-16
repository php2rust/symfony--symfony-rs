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

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::{AuthenticatorFactoryInterface, Authenticators};
use crate::dependency_injection::security_extension::invalid_configuration;

/// `CheckLdapCredentialsListener::class`.
const CHECK_LDAP_CREDENTIALS_LISTENER: &str =
    "Symfony\\Component\\Ldap\\Security\\CheckLdapCredentialsListener";
/// `LdapAuthenticator::class`.
const LDAP_AUTHENTICATOR: &str = "Symfony\\Component\\Ldap\\Security\\LdapAuthenticator";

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
            .end();
        Ok(())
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
