//! Port of Symfony\Component\Ldap\LdapInterface.php, with the
//! `ldap_escape()` function of PHP that its `escape()` implementations
//! call.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap LdapInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::adapter::connection_interface::SaslBind;
use crate::adapter::{EntryManagerInterface, QueryRef};
use crate::exception::Error;

/// `LdapInterface::ESCAPE_FILTER` (`LDAP_ESCAPE_FILTER`).
pub const ESCAPE_FILTER: i64 = 0x01;
/// `LdapInterface::ESCAPE_DN` (`LDAP_ESCAPE_DN`).
pub const ESCAPE_DN: i64 = 0x02;

/// `interface LdapInterface`.
pub trait LdapInterface: Send + Sync + fmt::Debug {
    /// `bind($dn, $password)`.
    ///
    /// # Errors
    ///
    /// `ConnectionException` and its subclasses.
    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), Error>;

    /// `saslBind(...)`.
    ///
    /// # Errors
    ///
    /// `ConnectionException` and its subclasses.
    fn sasl_bind(&self, sasl: &SaslBind<'_>) -> Result<(), Error>;

    /// `whoami()`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    fn whoami(&self) -> Result<String, Error>;

    /// `query($dn, $query, $options)`.
    ///
    /// # Errors
    ///
    /// What the options resolver throws for the options.
    fn query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<QueryRef, Error>;

    /// `getEntryManager()`.
    ///
    /// # Errors
    ///
    /// What the options resolver throws for the connection options.
    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error>;

    /// `escape($subject, $ignore, $flags)`.
    fn escape(&self, subject: &str, ignore: &str, flags: i64) -> String;
}

/// PHP's `ldap_escape($value, $ignore, $flags)`: with no flag every
/// character is escaped; `LDAP_ESCAPE_FILTER` escapes `\ * ( )` and NUL,
/// `LDAP_ESCAPE_DN` escapes `\ , = + < > ; " #`; characters of `$ignore`
/// are kept.
pub fn escape(subject: &str, ignore: &str, flags: i64) -> String {
    let ignore = ignore.as_bytes();
    let all = flags & (ESCAPE_FILTER | ESCAPE_DN) == 0;
    let mut out = Vec::with_capacity(subject.len());
    for &byte in subject.as_bytes() {
        let filter = flags & ESCAPE_FILTER != 0 && matches!(byte, b'\\' | b'*' | b'(' | b')' | 0);
        let dn = flags & ESCAPE_DN != 0
            && matches!(
                byte,
                b'\\' | b',' | b'=' | b'+' | b'<' | b'>' | b';' | b'"' | b'#'
            );
        if (filter || dn || all) && !ignore.contains(&byte) {
            out.extend_from_slice(format!("\\{byte:02x}").as_bytes());
        } else {
            out.push(byte);
        }
    }
    // Only ASCII bytes are escaped, so what is kept of `subject` stays
    // whole UTF-8, unless `$ignore` keeps part of a character.
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}
