//! Port of Symfony\Component\Ldap\Ldap.php: the entry point, delegating
//! to an adapter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Ldap.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::adapter::connection_interface::SaslBind;
use crate::adapter::ext_ldap::Adapter;
use crate::adapter::{AdapterInterface, EntryManagerInterface, QueryRef};
use crate::exception::{Class, Error};
use crate::ldap_interface::LdapInterface;

/// `Ldap::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Ldap";

/// `final class Ldap implements LdapInterface`.
#[derive(Debug, Clone)]
pub struct Ldap {
    adapter: Arc<dyn AdapterInterface>,
}

impl Ldap {
    /// `new Ldap($adapter)`.
    pub fn new(adapter: Arc<dyn AdapterInterface>) -> Self {
        Self { adapter }
    }

    /// `reset()`: resets the adapter, when its class has the method.
    pub fn reset(&self) {
        self.adapter.reset();
    }

    /// `Ldap::create($adapter, $config)`.
    ///
    /// # Errors
    ///
    /// `DriverNotFoundException` for another adapter than `ext_ldap`.
    pub fn create(adapter: &str, config: PhpArray) -> Result<Self, Error> {
        if adapter != "ext_ldap" {
            return Err(Error::new(
                Class::DriverNotFound,
                format!(
                    "Adapter \"{adapter}\" not found. Only \"ext_ldap\" is supported at the moment."
                ),
            ));
        }
        Ok(Self::new(Arc::new(Adapter::new(config))))
    }
}

impl LdapInterface for Ldap {
    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), Error> {
        self.adapter.get_connection()?.bind(dn, password)
    }

    fn sasl_bind(&self, sasl: &SaslBind<'_>) -> Result<(), Error> {
        self.adapter.get_connection()?.sasl_bind(sasl)
    }

    fn whoami(&self) -> Result<String, Error> {
        self.adapter.get_connection()?.whoami()
    }

    fn query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<QueryRef, Error> {
        self.adapter.create_query(dn, query, options)
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error> {
        self.adapter.get_entry_manager()
    }

    fn escape(&self, subject: &str, ignore: &str, flags: i64) -> String {
        self.adapter.escape(subject, ignore, flags)
    }
}
