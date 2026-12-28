//! Port of Symfony\Component\Form\FormTypeInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormTypeInterface.php AbstractType.php ButtonTypeInterface.php SubmitButtonTypeInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_options_resolver::OptionsResolver;

use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_view::FormViewRef;
use crate::util::string_util::StringUtil;

/// A shared form type.
pub type FormTypeRef = Arc<dyn FormTypeInterface>;

/// The class name of `FormType`, the parent `AbstractType` gives.
pub const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

/// `FormTypeInterface`. The default methods are `AbstractType`'s.
pub trait FormTypeInterface: Any + Send + Sync {
    /// The class name (`$type::class`).
    fn class(&self) -> &'static str;

    /// `getParent()`: `FormType` by default.
    fn get_parent(&self) -> Option<String> {
        Some(FORM_TYPE.to_owned())
    }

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

    /// `getBlockPrefix()`: by default the class's short name in snake
    /// case, without a `Type` suffix.
    fn get_block_prefix(&self) -> String {
        StringUtil::fqcn_to_block_prefix(self.class().as_bytes())
            .map_or_default(|prefix| prefix.to_string_lossy().into_owned())
    }

    /// `$type instanceof ButtonTypeInterface`.
    fn is_button_type(&self) -> bool {
        false
    }

    /// `$type instanceof SubmitButtonTypeInterface`.
    fn is_submit_button_type(&self) -> bool {
        false
    }

    /// `$type instanceof ButtonFlowTypeInterface`: its builder is a
    /// `ButtonFlowBuilder`.
    fn is_button_flow_type(&self) -> bool {
        false
    }

    /// `$type instanceof FormFlowTypeInterface`: its builder is a
    /// `FormFlowBuilder`.
    fn is_flow_type(&self) -> bool {
        false
    }

    /// The type as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
