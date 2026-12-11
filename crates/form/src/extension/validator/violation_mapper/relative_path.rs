//! Port of Symfony\Component\Form\Extension\Validator\ViolationMapper\RelativePath.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ViolationMapper/RelativePath.php

use std::fmt;
use std::ops::Deref;

use symfony_property_access::property_path::PropertyPath;

use crate::exception::Error;
use crate::form_interface::FormRef;

/// `RelativePath`: a property path relative to a form (its root).
pub struct RelativePath {
    root: FormRef,
    path: PropertyPath,
}

impl fmt::Debug for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelativePath")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl RelativePath {
    /// `new RelativePath($root, $propertyPath)`.
    ///
    /// # Errors
    ///
    /// What `new PropertyPath($propertyPath)` throws.
    pub fn new(root: FormRef, property_path: &str) -> Result<Self, Error> {
        let path = PropertyPath::new(property_path).map_err(|e| Error::php(e.to_thrown()))?;
        Ok(Self { root, path })
    }

    /// `getRoot()`.
    pub const fn get_root(&self) -> &FormRef {
        &self.root
    }
}

impl Deref for RelativePath {
    type Target = PropertyPath;

    fn deref(&self) -> &PropertyPath {
        &self.path
    }
}
