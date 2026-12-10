//! Port of Symfony\Component\Form\FormRegistryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormRegistryInterface.php

use std::sync::Arc;

use crate::exception::Error;
use crate::form_extension_interface::FormExtensionRef;
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// A shared form registry.
pub type FormRegistryRef = Arc<dyn FormRegistryInterface>;

/// `FormRegistryInterface`: the resolved form types by class name.
pub trait FormRegistryInterface: Send + Sync {
    /// `getType($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown type; `LogicException`
    /// for a circular parent chain.
    fn get_type(&self, name: &str) -> Result<ResolvedFormTypeRef, Error>;

    /// `hasType($name)`.
    fn has_type(&self, name: &str) -> bool;

    /// `getTypeGuesser()`: the extensions' guessers as one chain, or
    /// none.
    ///
    /// # Errors
    ///
    /// What loading a guesser throws.
    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error>;

    /// `getExtensions()`.
    fn get_extensions(&self) -> Vec<FormExtensionRef>;
}
