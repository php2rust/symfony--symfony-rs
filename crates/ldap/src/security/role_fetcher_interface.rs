//! Port of Symfony\Component\Ldap\Security\RoleFetcherInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/RoleFetcherInterface.php

use std::fmt;

use crate::entry::Entry;

/// `interface RoleFetcherInterface`: the roles of the user of an entry.
pub trait RoleFetcherInterface: Send + Sync + fmt::Debug {
    /// `fetchRoles($entry)`.
    fn fetch_roles(&self, entry: &Entry) -> Vec<String>;
}
