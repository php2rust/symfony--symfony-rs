//! Port of Symfony\Component\Serializer\Normalizer\FormErrorNormalizer.php:
//! a submitted, invalid form as its errors and the errors of its
//! children.
//!
//! The form is a PHP object that is a `FormInterface`: the normalizer
//! calls its `isSubmitted()`, `isValid()`, `all()`, `getErrors()` and
//! `getName()` methods, and the `getMessage()` and `getCause()` methods
//! of each error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/FormErrorNormalizer.php

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::{NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{Context, Result, SerializerComponent, php};

/// `FormErrorNormalizer::TITLE`.
pub const TITLE: &str = "title";
/// `FormErrorNormalizer::TYPE`.
pub const TYPE: &str = "type";
/// `FormErrorNormalizer::CODE`.
pub const CODE: &str = "status_code";

/// `FormInterface::class`.
pub const FORM_INTERFACE: &str = "Symfony\\Component\\Form\\FormInterface";

/// `FormErrorNormalizer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FormErrorNormalizer;

/// `$object->$method()`.
fn call(value: &Value, method: &str) -> Result<Value> {
    let Some(object) = value.as_object() else {
        return Err(Error::php(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                value.debug_type()
            ),
            0,
        )));
    };
    call_on(object, method)
}

fn call_on(object: &Object, method: &str) -> Result<Value> {
    object
        .call_method(method, &[])
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", object.class()),
                0,
            ))
        })
        .map_err(Error::php)
}

/// `foreach ($value as $item)`.
fn items(value: &Value) -> Result<Vec<Value>> {
    Ok(php::iterate(value)
        .map_err(Error::php)?
        .into_iter()
        .map(|(_, item)| item)
        .collect())
}

/// `convertFormErrorsToArray($data)`.
fn convert_form_errors_to_array(data: &Value) -> Result<Value> {
    let mut errors = Vec::new();
    for error in items(&call(data, "getErrors")?)? {
        errors.push(Value::Array(php2rs_compatibility_tools::value::php_array![
            "message" => call(&error, "getMessage")?,
            "cause" => call(&error, "getCause")?,
        ]));
    }
    Ok(Value::Array(PhpArray::list(errors)))
}

/// `convertFormChildrenToArray($data)`.
fn convert_form_children_to_array(data: &Value) -> Result<Value> {
    let mut children = PhpArray::new();
    for child in items(&call(data, "all")?)? {
        let mut child_data = php2rs_compatibility_tools::value::php_array![
            "errors" => convert_form_errors_to_array(&child)?,
        ];
        if call(&child, "all")?.is_truthy() {
            child_data.insert("children", convert_form_children_to_array(&child)?);
        }
        let name = call(&child, "getName")?;
        let key = Key::from_value(&name).unwrap_or_else(|| Key::from(""));
        children.insert(key, Value::Array(child_data));
    }
    Ok(Value::Array(children))
}

impl SupportedTypesInterface for FormErrorNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(FORM_INTERFACE.to_owned(), Some(false))]
    }
}

impl NormalizerInterface for FormErrorNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, context: &Context) -> Result<Value> {
        let mut error = php2rs_compatibility_tools::value::php_array![
            "title" => php::non_null(context, TITLE).cloned().unwrap_or_else(|| Value::from("Validation Failed")),
            "type" => php::non_null(context, TYPE).cloned().unwrap_or_else(|| Value::from("https://symfony.com/errors/form")),
            "code" => php::non_null(context, CODE).cloned().unwrap_or(Value::Null),
            "errors" => convert_form_errors_to_array(data)?,
        ];

        if call(data, "all")?.is_truthy() {
            error.insert("children", convert_form_children_to_array(data)?);
        }

        Ok(Value::Array(error))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        let Some(form) = data
            .as_object()
            .filter(|object| php::instance_of(object, FORM_INTERFACE))
        else {
            return Ok(false);
        };
        Ok(call_on(form, "isSubmitted")?.is_truthy() && !call_on(form, "isValid")?.is_truthy())
    }
}

impl SerializerComponent for FormErrorNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\FormErrorNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}
