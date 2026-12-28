//! Port of Symfony\Component\Ldap\Adapter\AdapterInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/AdapterInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use super::{ConnectionInterface, EntryManagerInterface, QueryRef};
use crate::exception::Error;

/// `interface AdapterInterface`.
pub trait AdapterInterface: Send + Sync + fmt::Debug {
    /// `getConnection()`.
    ///
    /// # Errors
    ///
    /// When the connection options do not resolve.
    fn get_connection(&self) -> Result<Arc<dyn ConnectionInterface>, Error>;

    /// `createQuery($dn, $query, $options)`.
    ///
    /// # Errors
    ///
    /// When the query options do not resolve.
    fn create_query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<QueryRef, Error>;

    /// `getEntryManager()`.
    ///
    /// # Errors
    ///
    /// When the connection options do not resolve.
    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error>;

    /// `escape($subject, $ignore, $flags)`.
    fn escape(&self, subject: &str, ignore: &str, flags: i64) -> String;

    /// `reset()`, for an adapter class that has the method; nothing for
    /// the others (`Ldap::reset()` checks `method_exists()`).
    fn reset(&self) {}
}
