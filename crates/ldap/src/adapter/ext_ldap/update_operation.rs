//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\UpdateOperation.php:
//! one operation of `EntryManager::applyOperations()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/UpdateOperation.php

use php2rs_compatibility_tools::value::PhpString;

use crate::exception::{Class, Error};

/// `LDAP_MODIFY_BATCH_ADD`.
pub const LDAP_MODIFY_BATCH_ADD: i64 = 0x01;
/// `LDAP_MODIFY_BATCH_REMOVE`.
pub const LDAP_MODIFY_BATCH_REMOVE: i64 = 0x02;
/// `LDAP_MODIFY_BATCH_REMOVE_ALL`.
pub const LDAP_MODIFY_BATCH_REMOVE_ALL: i64 = 0x12;
/// `LDAP_MODIFY_BATCH_REPLACE`.
pub const LDAP_MODIFY_BATCH_REPLACE: i64 = 0x03;

const VALID_OPERATION_TYPES: [i64; 4] = [
    LDAP_MODIFY_BATCH_ADD,
    LDAP_MODIFY_BATCH_REMOVE,
    LDAP_MODIFY_BATCH_REMOVE_ALL,
    LDAP_MODIFY_BATCH_REPLACE,
];

/// `class UpdateOperation`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOperation {
    operation_type: i64,
    attribute: String,
    values: Option<Vec<PhpString>>,
}

impl UpdateOperation {
    /// `new UpdateOperation($operationType, $attribute, $values)`.
    ///
    /// # Errors
    ///
    /// `UpdateOperationException` for an unknown type, or values given
    /// for `LDAP_MODIFY_BATCH_REMOVE_ALL`.
    pub fn new(
        operation_type: i64,
        attribute: impl Into<String>,
        values: Option<Vec<PhpString>>,
    ) -> Result<Self, Error> {
        if !VALID_OPERATION_TYPES.contains(&operation_type) {
            return Err(Error::new(
                Class::UpdateOperation,
                format!("\"{operation_type}\" is not a valid modification type."),
            ));
        }
        if operation_type == LDAP_MODIFY_BATCH_REMOVE_ALL && values.is_some() {
            return Err(Error::new(
                Class::UpdateOperation,
                "$values must be null for LDAP_MODIFY_BATCH_REMOVE_ALL operation, \"array\" given.",
            ));
        }
        Ok(Self {
            operation_type,
            attribute: attribute.into(),
            values,
        })
    }

    /// The operation type.
    pub const fn operation_type(&self) -> i64 {
        self.operation_type
    }

    /// The attribute.
    pub fn attribute(&self) -> &str {
        &self.attribute
    }

    /// The values (`None` for `LDAP_MODIFY_BATCH_REMOVE_ALL`).
    pub fn values(&self) -> Option<&[PhpString]> {
        self.values.as_deref()
    }
}
