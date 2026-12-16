//! Port of Symfony\Component\Ldap\Adapter\ConnectionInterface.php, with
//! the `saslBind()` and `whoami()` methods it declares in its doc block.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ConnectionInterface.php

use std::fmt;

pub use crate::php_ldap::SaslBind;
use crate::exception::Error;

/// `interface ConnectionInterface`.
pub trait ConnectionInterface: Send + Sync + fmt::Debug {
    /// `isBound()`.
    fn is_bound(&self) -> bool;

    /// `bind($dn, $password)`.
    ///
    /// # Errors
    ///
    /// `ConnectionException` and its subclasses.
    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), Error>;

    /// `saslBind($dn, $password, $mech, $realm, $authcId, $authzId, $props)`.
    ///
    /// # Errors
    ///
    /// `ConnectionException` and its subclasses.
    fn sasl_bind(&self, sasl: &SaslBind<'_>) -> Result<(), Error>;

    /// `whoami()`: the authenticated DN.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn whoami(&self) -> Result<String, Error>;
}
