//! Port of Symfony\Component\Form\Extension\Core\Type\IntegerType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/IntegerType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::number_options::{bool_option, rounding_mode, rounding_modes};
use super::{option, resolver_error};
use crate::exception::Error;
use crate::extension::core::data_transformer::IntegerToLocalizedStringTransformer;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `IntegerType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\IntegerType";

/// `IntegerType`: an integer in a text input, written for the locale.
#[derive(Debug, Default, Clone, Copy)]
pub struct IntegerType;

impl FormTypeInterface for IntegerType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let grouping = bool_option(options, "grouping");
        builder.add_view_transformer(
            Arc::new(IntegerToLocalizedStringTransformer::new(
                grouping,
                rounding_mode(options),
                (!grouping.unwrap_or(false)).then_some("en"),
            )),
            false,
        )?;
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        if option(options, "grouping").is_truthy() {
            view.with_vars(|vars| {
                vars.insert(Key::from("type"), Value::from("text"));
                let key = Key::from("attr");
                let mut attr = match vars.get(&key) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                attr.insert(Key::from("inputmode"), Value::from("numeric"));
                vars.insert(key, Value::Array(attr));
            });
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("grouping", DefaultValue::from(false)),
                // Integer cast rounds towards 0, so do the same when displaying fractions
                (
                    "rounding_mode",
                    DefaultValue::from(i64::from(NumberFormatter::ROUND_DOWN)),
                ),
                ("compound", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter an integer."),
                ),
            ])?;
            resolver.set_allowed_values("rounding_mode", rounding_modes())?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "integer".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
