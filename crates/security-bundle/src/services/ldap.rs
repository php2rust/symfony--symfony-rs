//! The run-time constructors of the LDAP services (feature `ldap`): the
//! `Ldap` service and its ext-ldap `Adapter`, the `ldap` user provider
//! (`security.user.provider.ldap`), and what the `-ldap` authenticator
//! factories add to a firewall (`LdapAuthenticator`,
//! `CheckLdapCredentialsListener` over `security.ldap_locator`).
//!
//! An adapter service holds an `AdapterInterface`, an LDAP service an
//! `LdapInterface` and a role fetcher a `RoleFetcherInterface`
//! ([`ServiceObject`]); an application's own ones (a test's stub
//! adapter, a role fetcher) are made the same way.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_ldap::adapter::AdapterInterface;
use symfony_ldap::adapter::ext_ldap::Adapter;
use symfony_ldap::security::check_ldap_credentials_listener::{self, LdapLocator};
use symfony_ldap::security::ldap_user_provider::{
    DefaultRoles, LdapUserProviderOptions, security_error,
};
use symfony_ldap::security::{
    CheckLdapCredentialsListener, LdapAuthenticator, LdapUserProvider, RoleFetcherInterface,
};
use symfony_ldap::{Error as LdapError, Ldap, LdapInterface};
use symfony_password_hasher::PasswordHasherFactoryInterface;
use symfony_security_core::Error as SecurityError;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_http::authentication::authenticator_manager::AuthenticatorObject;

use super::authenticators::authenticator;
use super::object::ServiceObject;
use super::{USER_PROVIDER_INTERFACES, add, optional, required, string, subscriber, type_error};

/// `AdapterInterface::class`.
pub const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Ldap\\Adapter\\AdapterInterface";
/// `LdapInterface::class`.
pub const LDAP_INTERFACE: &str = "Symfony\\Component\\Ldap\\LdapInterface";
/// `RoleFetcherInterface::class`.
pub const ROLE_FETCHER_INTERFACE: &str = "Symfony\\Component\\Ldap\\Security\\RoleFetcherInterface";

const EXT_LDAP_ADAPTER: &str = "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Adapter";
const LDAP: &str = "Symfony\\Component\\Ldap\\Ldap";
const LDAP_USER_PROVIDER: &str = "Symfony\\Component\\Ldap\\Security\\LdapUserProvider";
const LDAP_AUTHENTICATOR: &str = "Symfony\\Component\\Ldap\\Security\\LdapAuthenticator";
const AUTHENTICATOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface";
const PASSWORD_HASHER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface";
const ADAPTER_INTERFACES: &[&str] = &[ADAPTER_INTERFACE];
const LDAP_INTERFACES: &[&str] = &[LDAP_INTERFACE];
const SUBSCRIBER_INTERFACES: &[&str] =
    &["Symfony\\Component\\EventDispatcher\\EventSubscriberInterface"];

/// An adapter service of class `class`.
pub fn adapter_value(class: &str, adapter: Arc<dyn AdapterInterface>) -> Value {
    ServiceObject::value(class, ADAPTER_INTERFACES, adapter)
}

/// The adapter a value holds.
pub fn adapter_of(value: &Value) -> Option<Arc<dyn AdapterInterface>> {
    ServiceObject::<dyn AdapterInterface>::of(value)
}

/// An LDAP service of class `class`.
pub fn ldap_value(class: &str, ldap: Arc<dyn LdapInterface>) -> Value {
    ServiceObject::value(class, LDAP_INTERFACES, ldap)
}

/// The LDAP service a value holds.
pub fn ldap_of(value: &Value) -> Option<Arc<dyn LdapInterface>> {
    ServiceObject::<dyn LdapInterface>::of(value)
}

/// A role fetcher service of class `class`.
pub fn role_fetcher_value(class: &str, fetcher: Arc<dyn RoleFetcherInterface>) -> Value {
    const INTERFACES: &[&str] = &[ROLE_FETCHER_INTERFACE];
    ServiceObject::value(class, INTERFACES, fetcher)
}

/// The role fetcher a value holds.
pub fn role_fetcher_of(value: &Value) -> Option<Arc<dyn RoleFetcherInterface>> {
    ServiceObject::<dyn RoleFetcherInterface>::of(value)
}

/// `security.ldap_locator`: the container's `ServiceLocator` of the
/// `ldap` services.
struct Locator(Arc<ServiceLocator>);

impl LdapLocator for Locator {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(&self, id: &str) -> std::result::Result<Arc<dyn LdapInterface>, SecurityError> {
        let value = self
            .0
            .get(id)
            .map_err(|e| SecurityError::thrown(symfony_http_kernel::exception::to_thrown(&e)))?;
        ldap_of(&value).ok_or_else(|| {
            security_error(&LdapError::php(
                "TypeError",
                &["Error", "Throwable"],
                format!("The \"{id}\" service is not an LDAP service."),
            ))
        })
    }
}

/// The strings of an array argument.
fn strings(value: &Value) -> Vec<String> {
    value.as_array().map_or_else(Vec::new, |array| {
        array
            .values()
            .filter_map(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    })
}

/// Registers the constructors.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    symfony_ldap::security::php::register();
    // `new Adapter(array $config = [])`.
    add(registry, EXT_LDAP_ADAPTER, |arguments| {
        let config = argument(arguments, 0, "config")
            .as_array()
            .cloned()
            .unwrap_or_else(PhpArray::new);
        Ok(adapter_value(
            EXT_LDAP_ADAPTER,
            Arc::new(Adapter::new(config)),
        ))
    });
    // `new Ldap(AdapterInterface $adapter)`.
    add(registry, LDAP, |arguments| {
        let adapter = required(arguments, LDAP, 0, "adapter", ADAPTER_INTERFACE, adapter_of)?;
        Ok(ldap_value(LDAP, Arc::new(Ldap::new(adapter))))
    });
    // `new LdapUserProvider($ldap, $baseDn, $searchDn, $searchPassword,
    // $defaultRoles, $uidKey, $filter, $passwordAttribute, $extraFields)`.
    add(registry, LDAP_USER_PROVIDER, |arguments| {
        let class = LDAP_USER_PROVIDER;
        let ldap = required(arguments, class, 0, "ldap", LDAP_INTERFACE, ldap_of)?;
        let base_dn = string(arguments, 1, "baseDn").unwrap_or_default();
        let roles = argument(arguments, 4, "defaultRoles");
        let default_roles = if let Some(fetcher) = role_fetcher_of(&roles) {
            DefaultRoles::Fetcher(fetcher)
        } else if roles.is_null() || roles.as_array().is_some() {
            DefaultRoles::Roles(strings(&roles))
        } else {
            return Err(type_error(
                class,
                4,
                "defaultRoles",
                &format!("{ROLE_FETCHER_INTERFACE}|array"),
                &roles,
            ));
        };
        let options = LdapUserProviderOptions {
            search_dn: string(arguments, 2, "searchDn"),
            search_password: string(arguments, 3, "searchPassword"),
            default_roles,
            uid_key: string(arguments, 5, "uidKey"),
            filter: string(arguments, 6, "filter"),
            password_attribute: string(arguments, 7, "passwordAttribute"),
            extra_fields: strings(&argument(arguments, 8, "extraFields")),
        };
        Ok(ServiceObject::with_methods(
            class,
            USER_PROVIDER_INTERFACES,
            Arc::new(LdapUserProvider::new(ldap, base_dn, options))
                as Arc<dyn UserProviderInterface>,
            super::by_name::USER_PROVIDER_METHODS,
        ))
    });
    // `new LdapAuthenticator($authenticator, $ldapServiceId, $dnString,
    // $searchDn, $searchPassword, $queryString, $ldapUsersOnly)`.
    add(registry, LDAP_AUTHENTICATOR, |arguments| {
        let class = LDAP_AUTHENTICATOR;
        let decorated = required(
            arguments,
            class,
            0,
            "authenticator",
            AUTHENTICATOR_INTERFACE,
            AuthenticatorObject::of,
        )?;
        let text = |position, name, default: &str| {
            string(arguments, position, name).unwrap_or_else(|| default.to_owned())
        };
        let ldap = LdapAuthenticator::with_options(
            decorated,
            &text(1, "ldapServiceId", ""),
            &text(2, "dnString", "{user_identifier}"),
            &text(3, "searchDn", ""),
            &text(4, "searchPassword", ""),
            &text(5, "queryString", ""),
        )
        .with_ldap_users_only(argument(arguments, 6, "ldapUsersOnly").is_truthy());
        Ok(authenticator(&(Arc::new(ldap) as Arc<_>)))
    });
    register_listener(registry);
}

/// `new CheckLdapCredentialsListener(ContainerInterface $ldapLocator,
/// ?PasswordHasherFactoryInterface $hasherFactory, string $userClass)`.
fn register_listener(registry: &mut ClassRegistry) {
    add(
        registry,
        check_ldap_credentials_listener::CLASS,
        |arguments| {
            let class = check_ldap_credentials_listener::CLASS;
            let locator = required(
                arguments,
                class,
                0,
                "ldapLocator",
                "Psr\\Container\\ContainerInterface",
                arc_of::<ServiceLocator>,
            )?;
            let mut listener = CheckLdapCredentialsListener::new(Arc::new(Locator(locator)));
            if let Some(factory) = optional(
                arguments,
                class,
                1,
                "hasherFactory",
                PASSWORD_HASHER_FACTORY_INTERFACE,
                ServiceObject::<dyn PasswordHasherFactoryInterface>::of,
            )? {
                let user_class = string(arguments, 2, "userClass");
                listener = listener.with_hasher_factory(factory, user_class.as_deref());
            }
            Ok(subscriber(Arc::new(listener), SUBSCRIBER_INTERFACES))
        },
    );
}
