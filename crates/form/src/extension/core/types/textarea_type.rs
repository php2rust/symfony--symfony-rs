//! Port of Symfony\Component\Form\Extension\Core\Type\TextareaType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/TextareaType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::text_type;
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::util::string_util::StringUtil;

/// `TextareaType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextareaType";

/// `TextareaType`: a multi-line text input. It is also its own view
/// transformer, which normalizes the submitted newlines.
#[derive(Debug, Default, Clone, Copy)]
pub struct TextareaType;

impl FormTypeInterface for TextareaType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_view_transformer(Arc::new(Self), false)
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = (form, options);
        view.with_vars(|vars| {
            vars.insert(Key::from("pattern"), Value::Null);
            if let Some(Value::Array(attr)) = vars.get_mut(&Key::from("attr")) {
                attr.remove(&Key::from("pattern"));
            }
        });
        Ok(())
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "textarea".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl DataTransformerInterface for TextareaType {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        Ok(match value {
            Value::Null => Value::from(""),
            value => value.clone(),
        })
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let Value::String(string) = value else {
            return Ok(value.clone());
        };

        if string.as_bytes().is_empty() {
            return Ok(Value::Null);
        }

        Ok(Value::String(StringUtil::normalize_newlines(
            string.as_bytes(),
        )))
    }
}
