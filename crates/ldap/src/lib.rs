//! Port of the symfony/ldap component. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod adapter;
pub mod entry;
pub mod exception;
pub mod ldap;
pub mod ldap_interface;
pub mod php_ldap;
pub mod security;

pub use entry::Entry;
pub use exception::{Class, Error};
pub use ldap::Ldap;
pub use ldap_interface::LdapInterface;
