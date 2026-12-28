//! Port of Symfony\Component\Form\Extension\Core\Type\CheckboxType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/CheckboxType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::{array_option, option, resolver_error};
use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::data_transformer::boolean_to_string_transformer::BooleanToStringTransformer;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::php;

/// `CheckboxType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType";

/// `CheckboxType`: a checkbox. Its data is a boolean.
#[derive(Debug, Default, Clone, Copy)]
pub struct CheckboxType;

impl FormTypeInterface for CheckboxType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        // Unlike in other types, where the data is NULL by default, it
        // needs to be a Boolean here. setData(null) is not acceptable
        // for checkboxes and radio buttons (unless a custom model
        // transformer handles this case).
        // We cannot solve this case via overriding the "data" option, because
        // doing so also calls setDataLocked(true).
        let data = match option(options, "data") {
            Value::Null => Value::Bool(false),
            data => data,
        };
        builder.set_data(data)?;
        let true_value = php::string_cast(&option(options, "value"))?;
        let false_values = array_option(options, "false_values")
            .values()
            .cloned()
            .collect();
        builder.add_view_transformer(
            Arc::new(BooleanToStringTransformer::with_false_values(
                true_value,
                false_values,
            )?),
            false,
        )
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let checked = !matches!(form.get_view_data()?, Value::Null);
        view.with_vars(|vars| {
            vars.insert(Key::from("value"), option(options, "value"));
            vars.insert(Key::from("checked"), Value::Bool(checked));
        });
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let empty_data =
            Callable::new(|arguments| Ok(arguments.get(1).cloned().unwrap_or(Value::Null)));
        let is_empty_callback = Callable::new(|arguments| {
            Ok(Value::Bool(matches!(
                arguments.first(),
                Some(Value::Bool(false))
            )))
        });

        let false_values = PhpArray::from_iter([(Key::Int(0), Value::Null)]);

        resolver
            .set_defaults([
                ("value", DefaultValue::from("1")),
                ("empty_data", DefaultValue::from(empty_data.to_value())),
                ("compound", DefaultValue::from(false)),
                (
                    "false_values",
                    DefaultValue::from(Value::Array(false_values)),
                ),
                (
                    "invalid_message",
                    DefaultValue::from("The checkbox has an invalid value."),
                ),
                (
                    "is_empty_callback",
                    DefaultValue::from(is_empty_callback.to_value()),
                ),
            ])
            .map_err(|e| resolver_error(&e))?;

        resolver
            .set_allowed_types("false_values", ["array"])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "checkbox".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
