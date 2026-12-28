//! `unserialize()` for the classes of symfony/ldap that a session
//! stores: `LdapUser` and its `Entry`.
//!
//! [`register`] adds them to the classes of security-core's
//! `unserialize()` (`symfony_security_core::php::allow_classes`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown};

use super::ldap_user::{CLASS as LDAP_USER, LdapUser};
use crate::entry::{CLASS as ENTRY, Entry};

/// Adds `Entry` and `LdapUser` to an `unserialize()` class table.
pub fn allow_classes(classes: &mut Classes) {
    classes.allow_with_try(
        ENTRY,
        Arc::new(|data: PhpArray| {
            Entry::from_properties(&data)
                .map(|entry| Arc::new(entry) as Object)
                .ok_or_else(|| Thrown::new("TypeError", "Cannot unserialize the entry", 0))
        }),
    );
    classes.allow_with_try(
        LDAP_USER,
        Arc::new(|data: PhpArray| {
            LdapUser::unserialize(&data)
                .map(|user| Arc::new(user) as Object)
                .map_err(|e| e.to_thrown())
        }),
    );
}

/// Lets security-core's `unserialize()` build these classes.
pub fn register() {
    symfony_security_core::php::register_classes(allow_classes);
}
