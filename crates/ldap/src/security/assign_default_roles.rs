//! Port of Symfony\Component\Ldap\Security\AssignDefaultRoles.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/AssignDefaultRoles.php

use super::role_fetcher_interface::RoleFetcherInterface;
use crate::entry::Entry;

/// `final class AssignDefaultRoles`: the same roles for every entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignDefaultRoles {
    roles: Vec<String>,
}

impl AssignDefaultRoles {
    /// `new AssignDefaultRoles($roles)`.
    pub const fn new(roles: Vec<String>) -> Self {
        Self { roles }
    }
}

impl RoleFetcherInterface for AssignDefaultRoles {
    fn fetch_roles(&self, _entry: &Entry) -> Vec<String> {
        self.roles.clone()
    }
}
