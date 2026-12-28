//! Port of Symfony\Component\Form\Extension\Core\Type\TextType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/TextType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::{option, resolver_error};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `TextType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";

/// `TextType`: a text input. It is also the view transformer that turns
/// a submitted `null` into `''` when `empty_data` is `''`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TextType;

impl FormTypeInterface for TextType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        // When empty_data is explicitly set to an empty string,
        // a string should always be returned when NULL is submitted
        // This gives more control and thus helps preventing some issues
        // with PHP 7 which allows type hinting strings in functions
        // See https://github.com/symfony/symfony/issues/5906#issuecomment-203189375
        if Value::from("").identical(&option(options, "empty_data")) {
            builder.add_view_transformer(Arc::new(Self), false)?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([("compound", false)])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "text".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl DataTransformerInterface for TextType {
    fn transform(&self, data: &Value) -> Result<Value, Error> {
        // Model data should not be transformed
        Ok(data.clone())
    }

    fn reverse_transform(&self, data: &Value) -> Result<Value, Error> {
        Ok(match data {
            Value::Null => Value::from(""),
            data => data.clone(),
        })
    }
}
