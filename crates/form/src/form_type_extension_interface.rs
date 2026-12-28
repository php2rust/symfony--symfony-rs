//! Port of Symfony\Component\Form\FormTypeExtensionInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormTypeExtensionInterface.php AbstractTypeExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_options_resolver::OptionsResolver;

use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_view::FormViewRef;

/// A shared form type extension.
pub type FormTypeExtensionRef = Arc<dyn FormTypeExtensionInterface>;

/// `FormTypeExtensionInterface`. The default methods are
/// `AbstractTypeExtension`'s.
pub trait FormTypeExtensionInterface: Any + Send + Sync {
    /// `getExtendedTypes()`.
    fn get_extended_types(&self) -> Vec<String>;

    /// `configureOptions($resolver)`.
    ///
    /// # Errors
    ///
    /// What configuring the resolver throws.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let _ = resolver;
        Ok(())
    }

    /// `buildForm($builder, $options)`.
    ///
    /// # Errors
    ///
    /// What building the form throws.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = (builder, options);
        Ok(())
    }

    /// `buildView($view, $form, $options)`.
    ///
    /// # Errors
    ///
    /// What building the view throws.
    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = (view, form, options);
        Ok(())
    }

    /// `finishView($view, $form, $options)`.
    ///
    /// # Errors
    ///
    /// What finishing the view throws.
    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = (view, form, options);
        Ok(())
    }

    /// The class name.
    fn class(&self) -> &'static str;

    /// The extension as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
