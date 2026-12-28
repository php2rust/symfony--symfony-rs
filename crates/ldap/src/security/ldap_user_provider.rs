//! Port of Symfony\Component\Ldap\Security\LdapUserProvider.php: loads
//! users from an LDAP directory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/LdapUserProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_security_core::exception::{Class as SecurityClass, Error};
use symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;
use symfony_security_core::user::user_interface::{UserInterface, UserRef};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::assign_default_roles::AssignDefaultRoles;
use super::ldap_user::{CLASS as LDAP_USER, LdapUser};
use super::role_fetcher_interface::RoleFetcherInterface;
use crate::entry::Entry;
use crate::exception::{Class, EXCEPTION_INTERFACE, Error as LdapError};
use crate::ldap_interface::{ESCAPE_FILTER, LdapInterface};

/// `LdapUserProvider::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Security\\LdapUserProvider";

/// `$defaultRoles`: a list of roles or a role fetcher.
#[derive(Debug, Clone)]
pub enum DefaultRoles {
    /// The same roles for every user (`AssignDefaultRoles`).
    Roles(Vec<String>),
    /// A role fetcher.
    Fetcher(Arc<dyn RoleFetcherInterface>),
}

impl Default for DefaultRoles {
    fn default() -> Self {
        Self::Roles(Vec::new())
    }
}

/// The optional arguments of the constructor, with their defaults.
#[derive(Debug, Clone, Default)]
pub struct LdapUserProviderOptions {
    /// `$searchDn`.
    pub search_dn: Option<String>,
    /// `$searchPassword`.
    pub search_password: Option<String>,
    /// `$defaultRoles`.
    pub default_roles: DefaultRoles,
    /// `$uidKey` (`sAMAccountName`).
    pub uid_key: Option<String>,
    /// `$filter` (`({uid_key}={user_identifier})`).
    pub filter: Option<String>,
    /// `$passwordAttribute`.
    pub password_attribute: Option<String>,
    /// `$extraFields`.
    pub extra_fields: Vec<String>,
}

/// The error of an LDAP exception, thrown through the security layer.
pub fn security_error(error: &LdapError) -> Error {
    Error::thrown(error.to_thrown())
}

/// `class LdapUserProvider implements UserProviderInterface,
/// PasswordUpgraderInterface`.
#[derive(Debug)]
pub struct LdapUserProvider {
    ldap: Arc<dyn LdapInterface>,
    base_dn: String,
    search_dn: Option<String>,
    search_password: Option<String>,
    uid_key: String,
    default_search: String,
    role_fetcher: Arc<dyn RoleFetcherInterface>,
    password_attribute: Option<String>,
    extra_fields: Vec<String>,
}

impl LdapUserProvider {
    /// `new LdapUserProvider($ldap, $baseDn, ...)`.
    pub fn new(
        ldap: Arc<dyn LdapInterface>,
        base_dn: impl Into<String>,
        options: LdapUserProviderOptions,
    ) -> Self {
        let uid_key = options
            .uid_key
            .unwrap_or_else(|| "sAMAccountName".to_owned());
        let filter = options
            .filter
            .unwrap_or_else(|| "({uid_key}={user_identifier})".to_owned());
        let default_search = filter.replace("{uid_key}", &uid_key);
        let role_fetcher: Arc<dyn RoleFetcherInterface> = match options.default_roles {
            DefaultRoles::Roles(roles) => Arc::new(AssignDefaultRoles::new(roles)),
            DefaultRoles::Fetcher(fetcher) => fetcher,
        };
        Self {
            ldap,
            base_dn: base_dn.into(),
            search_dn: options.search_dn,
            search_password: options.search_password,
            uid_key,
            default_search,
            role_fetcher,
            password_attribute: options.password_attribute,
            extra_fields: options.extra_fields,
        }
    }

    fn not_found(message: String, identifier: &str) -> Error {
        Error::new(
            SecurityClass::UserNotFound(Some(identifier.to_owned())),
            message,
        )
    }

    /// `loadUser($identifier, $entry)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a missing or multi-valued
    /// attribute.
    pub fn load_user(&self, identifier: &str, entry: &Entry) -> Result<UserRef, Error> {
        let mut password = None;
        let mut extra_fields = PhpArray::new();
        if let Some(attribute) = &self.password_attribute {
            password = self
                .get_attribute_value(entry, attribute)?
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned());
        }
        for field in &self.extra_fields {
            extra_fields.insert(field.as_str(), self.get_attribute_value(entry, field)?);
        }
        let roles = self.role_fetcher.fetch_roles(entry);
        Ok(LdapUser::new(
            entry.clone(),
            identifier,
            password.as_deref(),
            roles,
            extra_fields,
        )?
        .into_ref())
    }

    fn get_attribute_value(&self, entry: &Entry, attribute: &str) -> Result<Value, Error> {
        let Some(values) = entry.get_attribute(attribute, true) else {
            return Err(Error::new(
                SecurityClass::InvalidArgument,
                format!(
                    "Missing attribute \"{attribute}\" for user \"{}\".",
                    entry.get_dn()
                ),
            ));
        };
        let single =
            attribute == self.uid_key || self.password_attribute.as_deref() == Some(attribute);
        if !single {
            return Ok(Value::Array(PhpArray::list(
                values.iter().cloned().map(Value::String),
            )));
        }
        let [value] = values else {
            return Err(Error::new(
                SecurityClass::InvalidArgument,
                format!("Attribute \"{attribute}\" has multiple values."),
            ));
        };
        Ok(Value::String(value.clone()))
    }

    fn unsupported(user: &UserRef) -> Error {
        Error::new(
            SecurityClass::UnsupportedUser,
            format!("Instances of \"{}\" are not supported.", user.class()),
        )
    }

    fn attributes(&self) -> Value {
        if self.extra_fields.is_empty() {
            return Value::from("*");
        }
        let mut attributes: Vec<String> = Vec::new();
        let first = [
            Some(self.uid_key.as_str()),
            self.password_attribute.as_deref(),
        ];
        let merged = first
            .into_iter()
            .flatten()
            .filter(|a| !a.is_empty() && *a != "0")
            .chain(self.extra_fields.iter().map(String::as_str));
        for attribute in merged {
            if !attributes.iter().any(|a| a == attribute) {
                attributes.push(attribute.to_owned());
            }
        }
        Value::Array(PhpArray::list(
            attributes.iter().map(|a| Value::from(a.as_str())),
        ))
    }
}

impl UserProviderInterface for LdapUserProvider {
    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        let raw_identifier = identifier;
        match self
            .ldap
            .bind(self.search_dn.as_deref(), self.search_password.as_deref())
        {
            Err(e) if e.is_a(&Class::InvalidCredentials.name()) => {
                return Err(security_error(&LdapError::empty(
                    Class::InvalidSearchCredentials,
                )));
            }
            Err(e) => return Err(security_error(&e)),
            Ok(()) => {}
        }
        let identifier = self.ldap.escape(identifier, "", ESCAPE_FILTER);
        let query = self
            .default_search
            .replace("{user_identifier}", &identifier);
        let mut options = PhpArray::new();
        options.insert("filter", self.attributes());
        let search = self
            .ldap
            .query(&self.base_dn, &query, &options)
            .map_err(|e| security_error(&e))?;
        let entries = search.execute().map_err(|e| security_error(&e))?;
        let count = entries.count().map_err(|e| security_error(&e))?;
        if count == 0 {
            return Err(Self::not_found(
                format!("User \"{identifier}\" not found."),
                &identifier,
            ));
        }
        if count > 1 {
            return Err(Self::not_found(
                "More than one user found.".to_owned(),
                &identifier,
            ));
        }
        let entry = entries
            .offset_get(0)
            .map_err(|e| security_error(&e))?
            .ok_or_else(|| {
                Error::php(
                    "TypeError",
                    format!(
                        "{CLASS}::loadUser(): Argument #2 ($entry) must be of type Symfony\\Component\\Ldap\\Entry, null given"
                    ),
                )
            })?;
        let mut uids: Vec<String> = entry
            .get_attribute(&self.uid_key, false)
            .unwrap_or_default()
            .iter()
            .map(|uid| uid.to_string_lossy().into_owned())
            .collect();
        if uids.len() > 1 {
            uids.retain(|uid| uid.eq_ignore_ascii_case(raw_identifier));
        }
        let [uid] = uids.as_slice() else {
            return Err(Self::not_found(
                format!(
                    "User \"{identifier}\" has no matching \"{}\" attribute.",
                    self.uid_key
                ),
                &identifier,
            ));
        };
        self.load_user(uid, &entry)
    }

    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        let Some(ldap_user) = LdapUser::of(user) else {
            return Err(Self::unsupported(user));
        };
        Ok(LdapUser::new(
            ldap_user.get_entry(),
            &ldap_user.get_user_identifier(),
            ldap_user.password().as_deref(),
            ldap_user.get_roles(),
            ldap_user.get_extra_fields().clone(),
        )?
        .into_ref())
    }

    fn supports_class(&self, class: &str) -> bool {
        class == LDAP_USER
    }

    fn class(&self) -> &'static str {
        CLASS
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        Some(self)
    }
}

impl PasswordUpgraderInterface for LdapUserProvider {
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error> {
        let Some(ldap_user) = LdapUser::of(user) else {
            return Err(Self::unsupported(user));
        };
        let Some(attribute) = &self.password_attribute else {
            return Ok(());
        };
        ldap_user.update_entry(|entry| {
            entry.set_attribute(attribute.clone(), vec![new_hashed_password.into()]);
        });
        let updated = self
            .ldap
            .get_entry_manager()
            .and_then(|manager| manager.update(&ldap_user.get_entry()));
        match updated {
            Ok(()) => {
                ldap_user.set_password(Some(new_hashed_password));
                Ok(())
            }
            // ignore failed password upgrades
            Err(e) if e.is_a(EXCEPTION_INTERFACE) => Ok(()),
            Err(e) => Err(security_error(&e)),
        }
    }
}
