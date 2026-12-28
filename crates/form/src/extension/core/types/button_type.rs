//! Port of Symfony\Component\Form\Extension\Core\Type\ButtonType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/ButtonType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::{base_type, resolver_error};
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `ButtonType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType";

/// `ButtonType`: a button.
#[derive(Debug, Default, Clone, Copy)]
pub struct ButtonType;

impl FormTypeInterface for ButtonType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_parent(&self) -> Option<String> {
        None
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        base_type::build_form(builder, options)
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        base_type::build_view(view, form, options)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        base_type::configure_options(resolver)?;
        resolver
            .set_default("auto_initialize", Value::Bool(false))
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "button".to_owned()
    }

    fn is_button_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
