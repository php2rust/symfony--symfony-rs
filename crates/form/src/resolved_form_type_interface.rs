//! Port of Symfony\Component\Form\ResolvedFormTypeInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ResolvedFormTypeInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_options_resolver::OptionsResolver;

use crate::exception::Error;
use crate::form_builder_interface::{FormBuilderInterface, FormBuilderRef};
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::FormRef;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;
use crate::form_view::FormViewRef;

/// A shared resolved form type.
pub type ResolvedFormTypeRef = Arc<dyn ResolvedFormTypeInterface>;

/// `ResolvedFormTypeInterface`: a form type with its parent and its type
/// extensions.
pub trait ResolvedFormTypeInterface: Any + Send + Sync {
    /// `getBlockPrefix()`.
    fn get_block_prefix(&self) -> String;

    /// `getParent()`.
    fn get_parent(&self) -> Option<ResolvedFormTypeRef>;

    /// `getInnerType()`.
    fn get_inner_type(&self) -> FormTypeRef;

    /// `getTypeExtensions()`.
    fn get_type_extensions(&self) -> Vec<FormTypeExtensionRef>;

    /// `createBuilder($factory, $name, $options)`.
    ///
    /// # Errors
    ///
    /// What resolving the options throws.
    fn create_builder(
        &self,
        factory: &FormFactoryRef,
        name: &str,
        options: &PhpArray,
    ) -> Result<FormBuilderRef, Error>;

    /// `createView($form, $parent)`.
    ///
    /// # Errors
    ///
    /// What creating the view throws.
    fn create_view(
        &self,
        form: &FormRef,
        parent: Option<&FormViewRef>,
    ) -> Result<FormViewRef, Error>;

    /// `buildForm($builder, $options)`.
    ///
    /// # Errors
    ///
    /// What the types throw.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error>;

    /// `buildView($view, $form, $options)`.
    ///
    /// # Errors
    ///
    /// What the types throw.
    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error>;

    /// `finishView($view, $form, $options)`.
    ///
    /// # Errors
    ///
    /// What the types throw.
    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error>;

    /// `getOptionsResolver()`.
    ///
    /// # Errors
    ///
    /// What configuring the options throws.
    fn get_options_resolver(&self) -> Result<OptionsResolver, Error>;

    /// The type as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
