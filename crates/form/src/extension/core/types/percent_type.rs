//! Port of Symfony\Component\Form\Extension\Core\Type\PercentType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/PercentType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::number_options::{bool_option, int_option, list, rounding_mode, rounding_modes};
use super::{option, resolver_error};
use crate::exception::Error;
use crate::extension::core::data_transformer::PercentToLocalizedStringTransformer;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `PercentType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType";

/// `PercentType`: a percentage in a text input.
#[derive(Debug, Default, Clone, Copy)]
pub struct PercentType;

impl FormTypeInterface for PercentType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let ty = option(options, "type");
        builder.add_view_transformer(
            Arc::new(PercentToLocalizedStringTransformer::new(
                int_option(options, "scale"),
                match &ty {
                    Value::String(ty) => ty.to_str(),
                    _ => None,
                },
                rounding_mode(options),
                bool_option(options, "html5"),
            )?),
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
        view.with_vars(|vars| {
            vars.insert(Key::from("symbol"), option(options, "symbol"));
            if option(options, "html5").is_truthy() {
                vars.insert(Key::from("type"), Value::from("number"));
            }
        });
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("scale", DefaultValue::from(0)),
                (
                    "rounding_mode",
                    DefaultValue::from(i64::from(NumberFormatter::ROUND_HALFUP)),
                ),
                ("symbol", DefaultValue::from("%")),
                ("type", DefaultValue::from("fractional")),
                ("compound", DefaultValue::from(false)),
                ("html5", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a percentage value."),
                ),
            ])?;
            resolver.set_allowed_values("type", list(&["fractional", "integer"]))?;
            resolver.set_allowed_values("rounding_mode", rounding_modes())?;
            resolver.set_allowed_types("scale", "int")?;
            resolver.set_allowed_types("symbol", &["bool", "string"][..])?;
            resolver.set_allowed_types("html5", "bool")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "percent".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
