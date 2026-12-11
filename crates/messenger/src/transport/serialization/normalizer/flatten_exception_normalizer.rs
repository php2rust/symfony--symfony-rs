//! Port of Symfony\Component\Messenger\Transport\Serialization\Normalizer\FlattenExceptionNormalizer.php:
//! a `FlattenException` as an array and back, in messenger serialization
//! contexts only.
//!
//! A trace frame that is not an array is kept as `(array) $frame`: the
//! Rust `FlattenException` holds frames as arrays.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/Normalizer/FlattenExceptionNormalizer.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_error_handler::FlattenException;
use symfony_serializer::exception::Error;
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Result, SerializerComponent};

use super::super::MESSENGER_SERIALIZATION_CONTEXT;
use crate::stamp::FlattenExceptionObject;

/// `XmlEncoder::FORMAT`.
const XML: &str = "xml";

/// `FlattenExceptionNormalizer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct FlattenExceptionNormalizer;

impl FlattenExceptionNormalizer {
    /// `FlattenExceptionNormalizer::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\Normalizer\\FlattenExceptionNormalizer";

    /// `new FlattenExceptionNormalizer()`.
    pub fn new() -> Self {
        Self
    }

    /// `normalize($data)` of a `FlattenException`.
    pub fn normalize_exception(exception: &FlattenException) -> PhpArray {
        let mut array = PhpArray::new();
        array.insert(
            Key::from("message"),
            Value::String(exception.get_message().clone()),
        );
        array.insert(Key::from("code"), exception.get_code().clone());
        array.insert(
            Key::from("headers"),
            Value::Array(exception.get_headers().clone()),
        );
        array.insert(Key::from("class"), Value::from(exception.get_class()));
        array.insert(
            Key::from("file"),
            Value::String(exception.get_file().clone()),
        );
        array.insert(Key::from("line"), Value::Int(exception.get_line()));
        array.insert(
            Key::from("previous"),
            exception.get_previous().map_or(Value::Null, |previous| {
                Value::Array(Self::normalize_exception(previous))
            }),
        );
        array.insert(Key::from("status"), Value::Int(exception.get_status_code()));
        array.insert(
            Key::from("status_text"),
            Value::String(exception.get_status_text().clone()),
        );
        array.insert(
            Key::from("trace"),
            Value::Array(sanitize_trace(exception.get_trace())),
        );
        array.insert(
            Key::from("trace_as_string"),
            Value::String(exception.get_trace_as_string().clone()),
        );
        array
    }

    /// `denormalize($data, FlattenException::class, $format)`.
    ///
    /// # Errors
    ///
    /// `MissingConstructorArgumentsException` for an empty XML value,
    /// `NotNormalizableValueException` for data without the keys, and the
    /// `TypeError` of a setter.
    pub fn denormalize_exception(data: &Value, format: Option<&str>) -> Result<FlattenException> {
        // The XML encoder decodes null as an empty string: reporting it as
        // missing data makes a nullable argument receive null.
        if is_empty_string(data) && format == Some(XML) {
            return Err(Error::missing_constructor_arguments(
                format!(
                    "Cannot create an instance of \"{}\" from an empty value.",
                    FlattenException::CLASS
                ),
                Vec::new(),
                None,
            ));
        }

        let required = [
            "message",
            "code",
            "headers",
            "class",
            "file",
            "line",
            "status_text",
            "trace",
            "trace_as_string",
        ];
        let field = |name: &str| -> Option<Value> {
            data.as_array()?
                .get(&Key::from(name))
                .filter(|v| !v.is_null())
                .cloned()
        };
        if !required.iter().all(|name| field(name).is_some()) {
            return Err(Error::not_normalizable(format!(
                "The data is not a valid \"{}\" representation.",
                FlattenException::CLASS
            )));
        }
        let get = |name: &str| field(name).unwrap_or(Value::Null);

        let mut object = FlattenException::new();
        object.set_message(string_argument("setMessage", "message", &get("message"))?);
        // The XML encoder decodes an int as a string.
        let code = get("code");
        let code = match &code {
            Value::String(s) if format == Some(XML) && is_int_string(s) => {
                Value::Int(php_value::ops::to_int(&code))
            }
            _ => code,
        };
        object.set_code(code);
        object.set_status_code(int_argument(
            "setStatusCode",
            "code",
            &field("status").unwrap_or(Value::Int(500)),
        )?);
        object.set_class(
            string_argument("setClass", "class", &get("class"))?
                .to_string_lossy()
                .into_owned(),
        );
        object.set_file(string_argument("setFile", "file", &get("file"))?);
        object.set_line(int_argument("setLine", "line", &get("line"))?);
        object.set_status_text(string_argument(
            "setStatusText",
            "statusText",
            &get("status_text"),
        )?);
        // The XML encoder decodes an empty array or null as an empty
        // string, and a list of one frame as the frame itself.
        let headers = get("headers");
        object.set_headers(if is_empty_string(&headers) {
            PhpArray::new()
        } else {
            array_cast(&headers)
        });

        if let Some(previous) = field("previous").filter(|p| !is_empty_string(p)) {
            object.set_previous(Some(Arc::new(Self::denormalize_exception(
                &previous, format,
            )?)));
        }

        let trace = get("trace");
        let trace = if is_empty_string(&trace) {
            PhpArray::new()
        } else {
            array_cast(&trace)
        };
        let frames: Vec<PhpArray> = if trace.is_list() {
            trace.values().map(array_cast).collect()
        } else {
            vec![trace]
        };
        object.set_raw_trace(frames);
        object.set_trace_as_string(
            php_value::ops::to_string(&get("trace_as_string")).map_err(Error::php)?,
        );

        Ok(object)
    }
}

fn is_empty_string(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.as_bytes().is_empty())
}

/// `(string) (int) $code === $code`.
fn is_int_string(s: &PhpString) -> bool {
    php_value::ops::to_int(&Value::String(s.clone()))
        .to_string()
        .as_bytes()
        == s.as_bytes()
}

/// `(array) $value`.
fn array_cast(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        Value::Null => PhpArray::new(),
        Value::Object(object) => object.properties(),
        other => PhpArray::list([other.clone()]),
    }
}

/// `FlattenException::$setter(string $parameter)` in coercive mode.
fn string_argument(setter: &str, parameter: &str, value: &Value) -> Result<PhpString> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            php_value::ops::to_string(value).map_err(Error::php)
        }
        _ => Err(type_error(setter, parameter, "string", value)),
    }
}

/// `FlattenException::$setter(int $parameter)` in coercive mode.
fn int_argument(setter: &str, parameter: &str, value: &Value) -> Result<i64> {
    match value {
        Value::Int(i) => Ok(*i),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::String(s) if is_int_string(s) => Ok(php_value::ops::to_int(value)),
        _ => Err(type_error(setter, parameter, "int", value)),
    }
}

fn type_error(setter: &str, parameter: &str, expected: &str, value: &Value) -> Error {
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "{}::{setter}(): Argument #1 (${parameter}) must be of type {expected}, {} given",
            FlattenException::CLASS,
            value.debug_type()
        ),
        0,
    ))
}

/// `sanitizeTrace($trace)`: the frames without their `args`.
fn sanitize_trace(trace: &[PhpArray]) -> PhpArray {
    PhpArray::list(trace.iter().map(|frame| {
        let mut frame = frame.clone();
        frame.remove(&Key::from("args"));
        Value::Array(frame)
    }))
}

/// `$context[Serializer::MESSENGER_SERIALIZATION_CONTEXT] ?? false`.
fn in_messenger_context(context: &Context) -> bool {
    context
        .get(&Key::from(MESSENGER_SERIALIZATION_CONTEXT))
        .is_some_and(Value::is_truthy)
}

fn exception_of(data: &Value) -> Option<&FlattenExceptionObject> {
    data.as_object()?.downcast_ref::<FlattenExceptionObject>()
}

impl SupportedTypesInterface for FlattenExceptionNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(FlattenException::CLASS.to_owned(), Some(false))]
    }
}

impl NormalizerInterface for FlattenExceptionNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        let Some(exception) = exception_of(data) else {
            return Err(Error::php(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::getMessage()",
                    data.debug_type()
                ),
                0,
            )));
        };
        Ok(Value::Array(Self::normalize_exception(&exception.0)))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(exception_of(data).is_some() && in_messenger_context(context))
    }
}

impl DenormalizerInterface for FlattenExceptionNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        format: Option<&str>,
        _context: &Context,
    ) -> Result<Value> {
        let exception = Self::denormalize_exception(&data, format)?;
        Ok(FlattenExceptionObject::value(&Arc::new(exception)))
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(ty == FlattenException::CLASS && in_messenger_context(context))
    }
}

impl SerializerComponent for FlattenExceptionNormalizer {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
