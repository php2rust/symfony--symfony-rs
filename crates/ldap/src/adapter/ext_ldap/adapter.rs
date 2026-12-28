//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\Adapter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/Adapter.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;

use super::connection::Connection;
use super::entry_manager::EntryManager;
use super::query::Query;
use crate::adapter::adapter_interface::AdapterInterface;
use crate::adapter::connection_interface::ConnectionInterface;
use crate::adapter::entry_manager_interface::EntryManagerInterface;
use crate::adapter::query_interface::QueryRef;
use crate::exception::Error;
use crate::ldap_interface::{ESCAPE_DN, escape};

#[derive(Debug, Default)]
struct State {
    connection: Option<Arc<Connection>>,
    entry_manager: Option<Arc<EntryManager>>,
}

/// `class Adapter implements AdapterInterface`.
#[derive(Debug)]
pub struct Adapter {
    config: PhpArray,
    state: Mutex<State>,
}

impl Adapter {
    /// `new Adapter($config)`. The extension check of upstream has no
    /// counterpart: the client is always there.
    pub fn new(config: PhpArray) -> Self {
        Self {
            config,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getConnection()` as its own class.
    ///
    /// # Errors
    ///
    /// What the options resolver throws for the configuration.
    pub fn connection(&self) -> Result<Arc<Connection>, Error> {
        let mut state = self.state();
        if let Some(connection) = &state.connection {
            return Ok(Arc::clone(connection));
        }
        let connection = Arc::new(Connection::new(&self.config)?);
        state.connection = Some(Arc::clone(&connection));
        Ok(connection)
    }

    /// `getEntryManager()` as its own class.
    ///
    /// # Errors
    ///
    /// What the options resolver throws for the configuration.
    pub fn entry_manager(&self) -> Result<Arc<EntryManager>, Error> {
        if let Some(manager) = &self.state().entry_manager {
            return Ok(Arc::clone(manager));
        }
        let manager = Arc::new(EntryManager::new(self.connection()?));
        self.state().entry_manager = Some(Arc::clone(&manager));
        Ok(manager)
    }

    /// `createQuery($dn, $query, $options)` as its own class.
    ///
    /// # Errors
    ///
    /// What the options resolver throws.
    pub fn query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<Arc<Query>, Error> {
        Query::new(self.connection()?, dn, query, options)
    }
}

impl AdapterInterface for Adapter {
    fn get_connection(&self) -> Result<Arc<dyn ConnectionInterface>, Error> {
        Ok(self.connection()? as Arc<dyn ConnectionInterface>)
    }

    fn create_query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<QueryRef, Error> {
        Ok(self.query(dn, query, options)? as QueryRef)
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error> {
        Ok(self.entry_manager()? as Arc<dyn EntryManagerInterface>)
    }

    fn escape(&self, subject: &str, ignore: &str, flags: i64) -> String {
        let mut value = escape(subject, ignore, flags);
        // Per RFC 4514, leading/trailing spaces should be encoded in DNs,
        // as well as carriage returns.
        if flags & ESCAPE_DN != 0 {
            if value.starts_with(' ') {
                value = format!("\\20{}", &value[1..]);
            }
            if value.ends_with(' ') {
                value = format!("{}\\20", &value[..value.len() - 1]);
            }
            value = value.replace('\r', "\\0d");
        }
        value
    }

    fn reset(&self) {
        let mut state = self.state();
        state.entry_manager = None;
        state.connection = None;
    }
}
