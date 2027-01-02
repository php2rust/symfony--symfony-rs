//! Port of Symfony\Component\Serializer\Normalizer\ConstraintViolationListNormalizer.php:
//! a `ConstraintViolationListInterface` as an RFC 7807 problem (`type`,
//! `title`, `detail`, `violations`).
//!
//! The list and its violations are PHP objects of the validator
//! component: the normalizer traverses the list and calls the getters of
//! each violation, and reads the `payload` property of its constraint.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/ConstraintViolationListNormalizer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::Type;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::{NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::name_converter::NameConverterInterface;
use crate::{Context, Result, SerializerComponent, php};

/// `ConstraintViolationListNormalizer::INSTANCE`.
pub const INSTANCE: &str = "instance";
/// `ConstraintViolationListNormalizer::STATUS`.
pub const STATUS: &str = "status";
/// `ConstraintViolationListNormalizer::TITLE`.
pub const TITLE: &str = "title";
/// `ConstraintViolationListNormalizer::TYPE`.
pub const TYPE: &str = "type";
/// `ConstraintViolationListNormalizer::PAYLOAD_FIELDS`.
pub const PAYLOAD_FIELDS: &str = "payload_fields";

/// `ConstraintViolationListInterface::class`.
pub const CONSTRAINT_VIOLATION_LIST_INTERFACE: &str =
    "Symfony\\Component\\Validator\\ConstraintViolationListInterface";

/// `ConstraintViolationListNormalizer`.
#[derive(Default)]
pub struct ConstraintViolationListNormalizer {
    default_context: PhpArray,
    name_converter: Option<Arc<dyn NameConverterInterface>>,
}

impl std::fmt::Debug for ConstraintViolationListNormalizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConstraintViolationListNormalizer")
            .field("default_context", &self.default_context)
            .field("name_converter", &self.name_converter.is_some())
            .finish()
    }
}

impl ConstraintViolationListNormalizer {
    /// `new ConstraintViolationListNormalizer($defaultContext,
    /// $nameConverter)`.
    pub fn new(
        default_context: PhpArray,
        name_converter: Option<Arc<dyn NameConverterInterface>>,
    ) -> Self {
        Self {
            default_context,
            name_converter,
        }
    }

    /// `normalizePropertyPath()`: each segment of a dotted path through
    /// the name converter, with the class of the property before it.
    fn normalize_property_path(
        name_converter: &dyn NameConverterInterface,
        property_path: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        // "[key]" is a path in an array, but the brackets of "property[key]" are not part of the property name
        if !property_path.contains('.')
            && property_path.find('[').is_none_or(|position| position == 0)
        {
            return name_converter.normalize(property_path, class, format, context);
        }
        let mut result = Vec::new();
        let mut current_class = class.map(str::to_owned);
        for segment in property_path.split('.') {
            let (property_name, subscript) = segment
                .find('[')
                .map_or((segment, ""), |position| segment.split_at(position));
            result.push(format!(
                "{}{subscript}",
                name_converter.normalize(
                    property_name,
                    current_class.as_deref(),
                    format,
                    context
                )?
            ));
            current_class = property_class_from_reflection(current_class.as_deref(), property_name);
        }
        Ok(result.join("."))
    }
}

/// `getPropertyClassFromReflection()`: the class a property declares as
/// its type (`ReflectionNamedType`, not built in).
fn property_class_from_reflection(class: Option<&str>, property: &str) -> Option<String> {
    let info = php::class_info(class?)?;
    let ty = info
        .properties
        .iter()
        .find(|p| p.name == property)?
        .ty
        .as_ref()?;
    let name = php::named_type(ty)?;
    (!Type::Named(name.to_owned()).is_builtin()).then(|| name.to_owned())
}

/// `$violation->$getter()`.
fn get(object: &Object, getter: &str) -> Result<Value> {
    object
        .call_method(getter, &[])
        .unwrap_or(Ok(Value::Null))
        .map_err(Error::php)
}

/// `(string) $value`.
fn text(value: &Value) -> Result<String> {
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map(|s| s.to_string_lossy().into_owned())
        .map_err(Error::php)
}

/// `array_intersect_key($payload, $fields)`, with PHP's `TypeError`s.
fn array_intersect_key(payload: &Value, fields: &Value) -> Result<Value> {
    let type_error = |argument: &str, value: &Value| {
        Error::php(Thrown::new(
            "TypeError",
            format!(
                "array_intersect_key(): Argument {argument} must be of type array, {} given",
                value.debug_type()
            ),
            0,
        ))
    };
    let Value::Array(payload) = payload else {
        return Err(type_error("#1 ($array)", payload));
    };
    let Value::Array(fields) = fields else {
        return Err(type_error("#2", fields));
    };
    let mut result = PhpArray::new();
    for (key, value) in payload.iter() {
        if fields.get(key).is_some() {
            result.insert(key.clone(), value.clone());
        }
    }
    Ok(Value::Array(result))
}

/// `array_flip($fields)`: only the keys are used.
fn array_flip(fields: &PhpArray) -> PhpArray {
    let mut flipped = PhpArray::new();
    for (key, value) in fields.iter() {
        if let Some(flipped_key) = match value {
            Value::Int(_) | Value::String(_) => Key::from_value(value),
            _ => None,
        } {
            flipped.insert(flipped_key, key.to_value());
        }
    }
    flipped
}

impl SupportedTypesInterface for ConstraintViolationListNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(CONSTRAINT_VIOLATION_LIST_INTERFACE.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for ConstraintViolationListNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let key = Key::from(PAYLOAD_FIELDS);
        let mut payload_fields_to_serialize = context
            .get(&key)
            .or_else(|| self.default_context.get(&key))
            .cloned()
            .unwrap_or_else(|| Value::Array(PhpArray::new()));
        if let Value::Array(fields) = &payload_fields_to_serialize
            && !fields.is_empty()
        {
            payload_fields_to_serialize = Value::Array(array_flip(fields));
        }
        let serialize_payload =
            !matches!(&payload_fields_to_serialize, Value::Array(fields) if fields.is_empty());

        let mut violations = Vec::new();
        let mut messages = Vec::new();
        for (_, violation) in php::iterate(data).map_err(Error::php)? {
            let Some(violation) = violation.as_object() else {
                return Err(Error::php(Thrown::new(
                    "Error",
                    format!(
                        "Call to a member function getPropertyPath() on {}",
                        violation.debug_type()
                    ),
                    0,
                )));
            };
            let mut property_path = text(&get(violation, "getPropertyPath")?)?;
            if let Some(name_converter) = &self.name_converter {
                let root = get(violation, "getRoot")?;
                let class = root.as_object().map(|root| root.class().to_owned());
                property_path = Self::normalize_property_path(
                    name_converter.as_ref(),
                    &property_path,
                    class.as_deref(),
                    format,
                    context,
                )?;
            }

            let message = get(violation, "getMessage")?;
            let mut entry = php2rs_compatibility_tools::value::php_array![
                "propertyPath" => property_path.as_str(),
                "title" => message.clone(),
                "template" => get(violation, "getMessageTemplate")?,
                "parameters" => get(violation, "getParameters")?,
            ];
            let code = get(violation, "getCode")?;
            if !code.is_null() {
                entry.insert("type", Value::from(format!("urn:uuid:{}", text(&code)?)));
            }

            let constraint = get(violation, "getConstraint")?;
            if serialize_payload
                && let Some(constraint) = constraint.as_object()
                && let Some(payload) = constraint.properties().get(&Key::from("payload"))
                && payload.is_truthy()
            {
                let payload_fields =
                    if matches!(payload_fields_to_serialize, Value::Null | Value::Bool(true)) {
                        payload.clone()
                    } else {
                        array_intersect_key(payload, &payload_fields_to_serialize)?
                    };
                if payload_fields.is_truthy() {
                    entry.insert("payload", payload_fields);
                }
            }

            violations.push(Value::Array(entry));

            let prefix = if Value::from(property_path.as_str()).is_truthy() {
                format!("{property_path}: ")
            } else {
                String::new()
            };
            messages.push(format!("{prefix}{}", text(&message)?));
        }

        let option = |key: &str| php::option(context, &self.default_context, key).cloned();
        let mut result = PhpArray::new();
        result.insert(
            TYPE,
            option(TYPE).unwrap_or_else(|| Value::from("https://symfony.com/errors/validation")),
        );
        result.insert(
            TITLE,
            option(TITLE).unwrap_or_else(|| Value::from("Validation Failed")),
        );
        if let Some(status) = option(STATUS) {
            result.insert(STATUS, status);
        }
        if !messages.is_empty() {
            result.insert("detail", Value::from(messages.join("\n")));
        }
        if let Some(instance) = option(INSTANCE) {
            result.insert(INSTANCE, instance);
        }
        // `$result + ['violations' => $violations]`
        if result.get(&Key::from("violations")).is_none() {
            result.insert("violations", Value::Array(PhpArray::list(violations)));
        }
        Ok(Value::Array(result))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(
            data,
            CONSTRAINT_VIOLATION_LIST_INTERFACE,
        ))
    }
}

impl SerializerComponent for ConstraintViolationListNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\ConstraintViolationListNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}
