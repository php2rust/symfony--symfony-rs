//! Port of Symfony\Component\Form\FormExtensionInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormExtensionInterface.php

use std::sync::Arc;

use crate::exception::Error;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;

/// A shared form extension.
pub type FormExtensionRef = Arc<dyn FormExtensionInterface>;

/// `FormExtensionInterface`: provides types and type extensions.
/// `getTypeGuesser()` is not ported yet: no extension has a guesser.
pub trait FormExtensionInterface: Send + Sync {
    /// `getType($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a type the extension does not have.
    fn get_type(&self, name: &str) -> Result<FormTypeRef, Error>;

    /// `hasType($name)`.
    fn has_type(&self, name: &str) -> bool;

    /// `getTypeExtensions($name)`.
    ///
    /// # Errors
    ///
    /// What loading the extensions throws.
    fn get_type_extensions(&self, name: &str) -> Result<Vec<FormTypeExtensionRef>, Error>;

    /// `hasTypeExtensions($name)`.
    fn has_type_extensions(&self, name: &str) -> bool;
}
