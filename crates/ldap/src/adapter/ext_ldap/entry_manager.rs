//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\EntryManager.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/EntryManager.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::PhpString;

use super::connection::Connection;
use super::update_operation::{
    LDAP_MODIFY_BATCH_ADD, LDAP_MODIFY_BATCH_REMOVE, LDAP_MODIFY_BATCH_REMOVE_ALL, UpdateOperation,
};
use crate::adapter::connection_interface::ConnectionInterface;
use crate::adapter::entry_manager_interface::EntryManagerInterface;
use crate::entry::Entry;
use crate::exception::{Class, Error};
use crate::php_ldap::{Link, ModOperation, Modification};

/// `EntryManager::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\EntryManager";

/// `/(^[^,\\\\]*(?:\\\\.[^,\\\\]*)*),/`.
static RDN: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"/(^[^,\\]*(?:\\.[^,\\]*)*),/").ok());

/// `class EntryManager implements EntryManagerInterface`.
#[derive(Debug)]
pub struct EntryManager {
    connection: Arc<Connection>,
}

impl EntryManager {
    /// `new EntryManager($connection)`.
    pub const fn new(connection: Arc<Connection>) -> Self {
        Self { connection }
    }

    /// `getConnectionResource()`, then `f` on the link.
    fn on_resource<T>(&self, f: impl FnOnce(&mut Link) -> Result<T, Error>) -> Result<T, Error> {
        // If the connection is not bound, throw an exception. Users should
        // use an explicit bind call first.
        if !self.connection.is_bound() {
            return Err(Error::new(
                Class::NotBound,
                "Query execution is not possible without binding the connection first.",
            ));
        }
        self.connection.with_link(f)
    }

    fn failure(link: &Link, class: Class, message: &str) -> Error {
        Error::new(class, format!("{message}{}", link.error())).with_code(i64::from(link.errno()))
    }

    fn modify(
        &self,
        dn: &str,
        modifications: &[Modification],
        class: Class,
        message: &str,
    ) -> Result<(), Error> {
        self.on_resource(|link| {
            if link.modify(dn, modifications) {
                Ok(())
            } else {
                Err(Self::failure(link, class, message))
            }
        })
    }

    /// `addAttributeValues($entry, $attribute, $values)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    pub fn add_attribute_values(
        &self,
        entry: &Entry,
        attribute: &str,
        values: &[PhpString],
    ) -> Result<(), Error> {
        self.modify(
            entry.get_dn(),
            &[Modification {
                operation: ModOperation::Add,
                attribute: attribute.to_owned(),
                values: values.to_vec(),
            }],
            Class::Ldap,
            &format!(
                "Could not add values to entry \"{}\", attribute \"{attribute}\": ",
                entry.get_dn()
            ),
        )
    }

    /// `removeAttributeValues($entry, $attribute, $values)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `LdapException`.
    pub fn remove_attribute_values(
        &self,
        entry: &Entry,
        attribute: &str,
        values: &[PhpString],
    ) -> Result<(), Error> {
        self.modify(
            entry.get_dn(),
            &[Modification {
                operation: ModOperation::Delete,
                attribute: attribute.to_owned(),
                values: values.to_vec(),
            }],
            Class::Ldap,
            &format!(
                "Could not remove values from entry \"{}\", attribute \"{attribute}\": ",
                entry.get_dn()
            ),
        )
    }

    /// `applyOperations($dn, $operations)`.
    ///
    /// # Errors
    ///
    /// `NotBoundException`, `UpdateOperationException`.
    pub fn apply_operations(
        &self,
        dn: &str,
        operations: impl IntoIterator<Item = UpdateOperation>,
    ) -> Result<(), Error> {
        let modifications: Vec<Modification> = operations
            .into_iter()
            .map(|operation| Modification {
                operation: match operation.operation_type() {
                    LDAP_MODIFY_BATCH_ADD => ModOperation::Add,
                    LDAP_MODIFY_BATCH_REMOVE | LDAP_MODIFY_BATCH_REMOVE_ALL => ModOperation::Delete,
                    _ => ModOperation::Replace,
                },
                attribute: operation.attribute().to_owned(),
                values: operation.values().map_or_default(<[PhpString]>::to_vec),
            })
            .collect();
        self.modify(
            dn,
            &modifications,
            Class::UpdateOperation,
            &format!("Error executing UpdateOperation on \"{dn}\": "),
        )
    }

    /// `parseRdnFromEntry($entry)` (private upstream; the tests call it by
    /// reflection).
    ///
    /// # Errors
    ///
    /// `LdapException` for a DN without a parent.
    pub fn parse_rdn_from_entry(entry: &Entry) -> Result<String, Error> {
        let dn = entry.get_dn().as_bytes();
        RDN.as_ref()
            .and_then(|rdn| rdn.captures_from(dn, 0).ok().flatten())
            .and_then(|groups| groups.get(1).copied().flatten())
            .map(|(start, end)| String::from_utf8_lossy(&dn[start..end]).into_owned())
            .ok_or_else(|| {
                Error::new(
                    Class::Ldap,
                    format!(
                        "Entry \"{}\" malformed, could not parse RDN.",
                        entry.get_dn()
                    ),
                )
            })
    }
}

impl EntryManagerInterface for EntryManager {
    fn add(&self, entry: &Entry) -> Result<(), Error> {
        self.on_resource(|link| {
            if link.add(entry.get_dn(), entry.get_attributes()) {
                Ok(())
            } else {
                Err(Self::failure(
                    link,
                    Class::Ldap,
                    &format!("Could not add entry \"{}\": ", entry.get_dn()),
                ))
            }
        })
    }

    fn update(&self, entry: &Entry) -> Result<(), Error> {
        let modifications: Vec<Modification> = entry
            .get_changed_attributes()
            .map(|(attribute, values)| Modification {
                operation: ModOperation::Replace,
                attribute: attribute.clone(),
                values: values.clone(),
            })
            .collect();
        if modifications.is_empty() {
            return self.on_resource(|_| Ok(()));
        }
        self.modify(
            entry.get_dn(),
            &modifications,
            Class::Ldap,
            &format!("Could not update entry \"{}\": ", entry.get_dn()),
        )
    }

    fn remove(&self, entry: &Entry) -> Result<(), Error> {
        self.on_resource(|link| {
            if link.delete(entry.get_dn()) {
                Ok(())
            } else {
                Err(Self::failure(
                    link,
                    Class::Ldap,
                    &format!("Could not remove entry \"{}\": ", entry.get_dn()),
                ))
            }
        })
    }

    fn rename(&self, entry: &Entry, new_rdn: &str, remove_old_rdn: bool) -> Result<(), Error> {
        self.on_resource(|link| {
            if link.rename(entry.get_dn(), new_rdn, "", remove_old_rdn) {
                Ok(())
            } else {
                Err(Self::failure(
                    link,
                    Class::Ldap,
                    &format!(
                        "Could not rename entry \"{}\" to \"{new_rdn}\": ",
                        entry.get_dn()
                    ),
                ))
            }
        })
    }

    fn move_entry(&self, entry: &Entry, new_parent: &str) -> Result<(), Error> {
        let rdn = Self::parse_rdn_from_entry(entry)?;
        self.on_resource(|link| {
            // deleteOldRdn does not matter here, since the Rdn will not
            // be changing in the move.
            if link.rename(entry.get_dn(), &rdn, new_parent, true) {
                Ok(())
            } else {
                Err(Self::failure(
                    link,
                    Class::Ldap,
                    &format!(
                        "Could not move entry \"{}\" to \"{new_parent}\": ",
                        entry.get_dn()
                    ),
                ))
            }
        })
    }
}
