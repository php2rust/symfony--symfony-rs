//! Port of Symfony\Component\Form\Extension\Validator\ViolationMapper\MappingRule.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ViolationMapper/MappingRule.php

use std::fmt;

use crate::exception::{Class, Error};
use crate::form_interface::FormRef;

/// `MappingRule`: one entry of the `error_mapping` option of a form,
/// from a property path to a (nested) child.
pub struct MappingRule {
    origin: FormRef,
    property_path: String,
    target_path: String,
}

impl fmt::Debug for MappingRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MappingRule")
            .field("property_path", &self.property_path)
            .field("target_path", &self.target_path)
            .finish_non_exhaustive()
    }
}

impl MappingRule {
    /// `new MappingRule($origin, $propertyPath, $targetPath)`.
    pub fn new(
        origin: FormRef,
        property_path: impl Into<String>,
        target_path: impl Into<String>,
    ) -> Self {
        Self {
            origin,
            property_path: property_path.into(),
            target_path: target_path.into(),
        }
    }

    /// `getOrigin()`.
    pub const fn get_origin(&self) -> &FormRef {
        &self.origin
    }

    /// `match($propertyPath)`: the target when the rule maps exactly
    /// `property_path`.
    ///
    /// # Errors
    ///
    /// `ErrorMappingException` when the target does not exist.
    pub fn r#match(&self, property_path: &str) -> Result<Option<FormRef>, Error> {
        if property_path == self.property_path {
            self.get_target().map(Some)
        } else {
            Ok(None)
        }
    }

    /// `isPrefix($propertyPath)`: whether `property_path` is a prefix of
    /// the rule's path, up to a `[` or a `.`.
    pub fn is_prefix(&self, property_path: &str) -> bool {
        let own = self.property_path.as_bytes();
        let prefix = property_path.as_bytes();
        own.starts_with(prefix) && matches!(own.get(prefix.len()), Some(b'[' | b'.'))
    }

    /// `getTarget()`: the child the rule's target path names.
    ///
    /// # Errors
    ///
    /// `ErrorMappingException` when a child of the path does not exist.
    pub fn get_target(&self) -> Result<FormRef, Error> {
        let mut target = self.origin.clone();
        for child_name in self.target_path.split('.') {
            if !target.has(child_name) {
                return Err(Error::new(
                    Class::ErrorMapping,
                    format!(
                        "The child \"{child_name}\" of \"{}\" mapped by the rule \"{}\" in \"{}\" does not exist.",
                        target.get_name(),
                        self.target_path,
                        self.origin.get_name()
                    ),
                ));
            }
            target = target.get(child_name)?;
        }
        Ok(target)
    }
}
