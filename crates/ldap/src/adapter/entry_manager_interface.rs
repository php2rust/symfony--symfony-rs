//! Port of Symfony\Component\Ldap\Adapter\EntryManagerInterface.php.
//!
//! The methods return nothing here: PHP's `static` return is the manager
//! itself, for chained calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/EntryManagerInterface.php

use std::fmt;

use crate::entry::Entry;
use crate::exception::Error;

/// `interface EntryManagerInterface`.
pub trait EntryManagerInterface: Send + Sync + fmt::Debug {
    /// `add($entry)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn add(&self, entry: &Entry) -> Result<(), Error>;

    /// `update($entry)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn update(&self, entry: &Entry) -> Result<(), Error>;

    /// `move($entry, $newParent)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn move_entry(&self, entry: &Entry, new_parent: &str) -> Result<(), Error>;

    /// `rename($entry, $newRdn, $removeOldRdn)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn rename(&self, entry: &Entry, new_rdn: &str, remove_old_rdn: bool) -> Result<(), Error>;

    /// `remove($entry)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn remove(&self, entry: &Entry) -> Result<(), Error>;
}
