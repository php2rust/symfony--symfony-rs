//! Port of Symfony\Component\Form\Extension\Core\Type\NumberType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/NumberType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::number_options::{
    bool_option, grouping_normalizer, int_option, list, number_view, rounding_mode, rounding_modes,
};
use super::{option, resolver_error};
use crate::exception::Error;
use crate::extension::core::data_transformer::{
    NumberToLocalizedStringTransformer, StringToFloatTransformer,
};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `NumberType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType";

/// `NumberType`: a number in a text input, written for the locale.
#[derive(Debug, Default, Clone, Copy)]
pub struct NumberType;

impl FormTypeInterface for NumberType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let scale = int_option(options, "scale");
        builder.add_view_transformer(
            Arc::new(NumberToLocalizedStringTransformer::new(
                scale,
                bool_option(options, "grouping"),
                rounding_mode(options),
                option(options, "html5").is_truthy().then_some("en"),
            )),
            false,
        )?;
        if option(options, "input").identical(&Value::from("string")) {
            builder.add_model_transformer(Arc::new(StringToFloatTransformer::new(scale)), false)?;
        }
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        number_view(view, options);
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                // default scale is locale specific (usually around 3)
                ("scale", DefaultValue::from(Value::Null)),
                ("grouping", DefaultValue::from(false)),
                (
                    "rounding_mode",
                    DefaultValue::from(i64::from(NumberFormatter::ROUND_HALFUP)),
                ),
                ("compound", DefaultValue::from(false)),
                ("input", DefaultValue::from("number")),
                ("html5", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a number."),
                ),
            ])?;
            resolver.set_allowed_values("rounding_mode", rounding_modes())?;
            resolver.set_allowed_values("input", list(&["number", "string"]))?;
            resolver.set_allowed_types("scale", &["null", "int"][..])?;
            resolver.set_allowed_types("html5", "bool")?;
            resolver.set_normalizer("grouping", grouping_normalizer(true))?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "number".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
