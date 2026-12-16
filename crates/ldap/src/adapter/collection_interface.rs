//! Port of Symfony\Component\Ldap\Adapter\CollectionInterface.php: the
//! entries of a search, countable, traversable and readable by offset.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/CollectionInterface.php

use std::fmt;
use std::sync::Arc;

use crate::entry::Entry;
use crate::exception::Error;

/// `interface CollectionInterface extends \Countable, \IteratorAggregate,
/// \ArrayAccess`.
pub trait CollectionInterface: Send + Sync + fmt::Debug {
    /// `toArray()`.
    ///
    /// # Errors
    ///
    /// `LdapException`.
    fn to_array(&self) -> Result<Vec<Entry>, Error>;

    /// `count()`.
    ///
    /// # Errors
    ///
    /// `LdapException`.
    fn count(&self) -> Result<usize, Error>;

    /// `getIterator()`: the entries in order.
    ///
    /// # Errors
    ///
    /// `LdapException`.
    fn get_iterator(&self) -> Result<Vec<Entry>, Error> {
        self.to_array()
    }

    /// `offsetGet($offset)` (`$collection[$offset]`).
    ///
    /// # Errors
    ///
    /// `LdapException`.
    fn offset_get(&self, offset: usize) -> Result<Option<Entry>, Error> {
        Ok(self.to_array()?.into_iter().nth(offset))
    }

    /// `offsetExists($offset)`.
    ///
    /// # Errors
    ///
    /// `LdapException`.
    fn offset_exists(&self, offset: usize) -> Result<bool, Error> {
        Ok(self.offset_get(offset)?.is_some())
    }
}

/// A collection, shared.
pub type CollectionRef = Arc<dyn CollectionInterface>;
