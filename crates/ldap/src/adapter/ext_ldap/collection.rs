//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\Collection.php: the
//! entries of the pages of a query.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/Collection.php

use std::sync::{Arc, Mutex, PoisonError};

use super::connection::Connection;
use super::query::Query;
use crate::adapter::collection_interface::CollectionInterface;
use crate::entry::Entry;
use crate::exception::Error;
use crate::php_ldap::ResultEntry;

/// `class Collection implements CollectionInterface`.
#[derive(Debug)]
pub struct Collection {
    // The connection the results came from, kept open as PHP's
    // collection keeps it.
    _connection: Arc<Connection>,
    search: Arc<Query>,
    entries: Mutex<Option<Vec<Entry>>>,
}

impl Collection {
    /// `new Collection($connection, $search)`.
    pub fn new(connection: Arc<Connection>, search: Arc<Query>) -> Self {
        Self {
            _connection: connection,
            search,
            entries: Mutex::new(None),
        }
    }

    /// `offsetSet($offset, $value)`; `None` appends.
    ///
    /// # Errors
    ///
    /// `LdapException`.
    pub fn offset_set(&self, offset: Option<usize>, value: Entry) -> Result<(), Error> {
        let mut entries = self.load()?;
        match offset {
            Some(offset) if offset < entries.len() => entries[offset] = value,
            _ => entries.push(value),
        }
        *self.entries.lock().unwrap_or_else(PoisonError::into_inner) = Some(entries);
        Ok(())
    }

    /// `offsetUnset($offset)`.
    ///
    /// # Errors
    ///
    /// `LdapException`.
    pub fn offset_unset(&self, offset: usize) -> Result<(), Error> {
        let mut entries = self.load()?;
        if offset < entries.len() {
            entries.remove(offset);
        }
        *self.entries.lock().unwrap_or_else(PoisonError::into_inner) = Some(entries);
        Ok(())
    }

    fn load(&self) -> Result<Vec<Entry>, Error> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.is_none() {
            *entries = Some(self.get_iterator()?);
        }
        Ok(entries.clone().unwrap_or_default())
    }

    fn get_single_entry(entry: &ResultEntry) -> Entry {
        let mut single = Entry::with_dn(entry.dn.clone());
        for (name, values) in &entry.attributes {
            single.set_attribute(name.clone(), values.clone());
        }
        single.mark_as_unchanged();
        single
    }
}

impl CollectionInterface for Collection {
    fn to_array(&self) -> Result<Vec<Entry>, Error> {
        self.load()
    }

    fn count(&self) -> Result<usize, Error> {
        Ok(self
            .search
            .get_resources()
            .iter()
            .map(|result| result.entries.len())
            .sum())
    }

    fn get_iterator(&self) -> Result<Vec<Entry>, Error> {
        if self.count()? == 0 {
            return Ok(Vec::new());
        }
        Ok(self
            .search
            .get_resources()
            .iter()
            .flat_map(|result| result.entries.iter().map(Self::get_single_entry))
            .collect())
    }

    fn offset_get(&self, offset: usize) -> Result<Option<Entry>, Error> {
        Ok(self.load()?.into_iter().nth(offset))
    }
}
