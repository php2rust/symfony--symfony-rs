//! Port of Symfony\Component\Form\ResolvedFormTypeFactory.php and
//! ResolvedFormTypeFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ResolvedFormTypeFactory.php, ResolvedFormTypeFactoryInterface.php

use std::sync::Arc;

use crate::exception::Error;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;
use crate::resolved_form_type::ResolvedFormType;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// A shared resolved type factory.
pub type ResolvedFormTypeFactoryRef = Arc<dyn ResolvedFormTypeFactoryInterface>;

/// `ResolvedFormTypeFactoryInterface`.
pub trait ResolvedFormTypeFactoryInterface: Send + Sync {
    /// `createResolvedType($type, $typeExtensions, $parent)`.
    ///
    /// # Errors
    ///
    /// What creating the resolved type throws.
    fn create_resolved_type(
        &self,
        type_: FormTypeRef,
        type_extensions: Vec<FormTypeExtensionRef>,
        parent: Option<ResolvedFormTypeRef>,
    ) -> Result<ResolvedFormTypeRef, Error>;
}

/// `ResolvedFormTypeFactory`: creates [`ResolvedFormType`]s.
#[derive(Debug, Default)]
pub struct ResolvedFormTypeFactory;

impl ResolvedFormTypeFactoryInterface for ResolvedFormTypeFactory {
    fn create_resolved_type(
        &self,
        type_: FormTypeRef,
        type_extensions: Vec<FormTypeExtensionRef>,
        parent: Option<ResolvedFormTypeRef>,
    ) -> Result<ResolvedFormTypeRef, Error> {
        Ok(ResolvedFormType::new(type_, type_extensions, parent))
    }
}
