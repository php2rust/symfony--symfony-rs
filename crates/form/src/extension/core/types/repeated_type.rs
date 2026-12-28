//! Port of Symfony\Component\Form\Extension\Core\Type\RepeatedType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/RepeatedType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::{array_option, option, resolver_error, text_type};
use crate::exception::Error;
use crate::extension::core::data_transformer::ValueToDuplicatesTransformer;
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_type_interface::FormTypeInterface;
use crate::php;

/// `RepeatedType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType";

/// `RepeatedType`: two children of one type, whose submitted values must
/// be equal.
#[derive(Debug, Default, Clone, Copy)]
pub struct RepeatedType;

/// `(string) $options[$name]`.
fn string_option(options: &PhpArray, name: &str) -> Result<String, Error> {
    Ok(php::string_cast(&option(options, name))?
        .to_string_lossy()
        .into_owned())
}

impl FormTypeInterface for RepeatedType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        // Overwrite required option for child fields
        let required = option(options, "required");
        let mut first_options = array_option(options, "first_options");
        first_options.insert(Key::from("required"), required.clone());
        let mut second_options = array_option(options, "second_options");
        second_options.insert(Key::from("required"), required);

        let mut child_options = array_option(options, "options");
        if child_options
            .get(&Key::from("error_bubbling"))
            .is_none_or(Value::is_null)
        {
            child_options.insert(
                Key::from("error_bubbling"),
                option(options, "error_bubbling"),
            );
        }

        // children fields must always be mapped
        let mut default_options = PhpArray::new();
        default_options.insert(Key::from("mapped"), Value::from(true));

        let first_name = option(options, "first_name");
        let second_name = option(options, "second_name");
        let type_ = string_option(options, "type")?;

        builder.add_view_transformer(
            Arc::new(ValueToDuplicatesTransformer::new(vec![
                php::array_key(&first_name)?,
                php::array_key(&second_name)?,
            ])),
            false,
        )?;
        builder.add(
            BuilderChild::from(string_option(options, "first_name")?.as_str()),
            Some(&type_),
            php::array_merge(&[&child_options, &first_options, &default_options]),
        )?;
        builder.add(
            BuilderChild::from(string_option(options, "second_name")?.as_str()),
            Some(&type_),
            php::array_merge(&[&child_options, &second_options, &default_options]),
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("type", Value::from(text_type::CLASS)),
                ("options", Value::Array(PhpArray::new())),
                ("first_options", Value::Array(PhpArray::new())),
                ("second_options", Value::Array(PhpArray::new())),
                ("first_name", Value::from("first")),
                ("second_name", Value::from("second")),
                ("error_bubbling", Value::from(false)),
                ("invalid_message", Value::from("The values do not match.")),
            ])
            .map_err(|e| resolver_error(&e))?;

        for name in ["options", "first_options", "second_options"] {
            resolver
                .set_allowed_types(name, "array")
                .map_err(|e| resolver_error(&e))?;
        }
        Ok(())
    }

    fn get_block_prefix(&self) -> String {
        "repeated".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
