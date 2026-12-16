//! Port of Symfony\Component\Ldap\Adapter\QueryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/QueryInterface.php

use std::fmt;
use std::sync::Arc;

use super::CollectionRef;
use crate::exception::Error;

/// `QueryInterface::DEREF_NEVER`.
pub const DEREF_NEVER: i64 = 0x00;
/// `QueryInterface::DEREF_SEARCHING`.
pub const DEREF_SEARCHING: i64 = 0x01;
/// `QueryInterface::DEREF_FINDING`.
pub const DEREF_FINDING: i64 = 0x02;
/// `QueryInterface::DEREF_ALWAYS`.
pub const DEREF_ALWAYS: i64 = 0x03;
/// `QueryInterface::SCOPE_BASE`.
pub const SCOPE_BASE: &str = "base";
/// `QueryInterface::SCOPE_ONE`.
pub const SCOPE_ONE: &str = "one";
/// `QueryInterface::SCOPE_SUB`.
pub const SCOPE_SUB: &str = "sub";

/// `interface QueryInterface`.
pub trait QueryInterface: Send + Sync + fmt::Debug {
    /// `execute()`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn execute(&self) -> Result<CollectionRef, Error>;
}

/// A query, shared.
pub type QueryRef = Arc<dyn QueryInterface>;
