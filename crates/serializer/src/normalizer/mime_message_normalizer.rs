//! Port of Symfony\Component\Serializer\Normalizer\MimeMessageNormalizer.php:
//! normalizes the Mime component's messages, headers, addresses and
//! parts with a [`PropertyNormalizer`], and denormalizes them back.
//!
//! The Mime component's classes are PHP objects here: a `Headers`
//! object's private `headers` property is read from its properties, and
//! `new Headers(...)` and `new RawMessage(...)` create objects of the
//! classes registered with [`php::register_class`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/MimeMessageNormalizer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::date_time_zone_normalizer::deserialization_path;
use super::property_normalizer::CLASS as PROPERTY_NORMALIZER;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{
    Component, Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent, php,
};

const MIME: &str = "Symfony\\Component\\Mime\\";
/// `RawMessage::class`.
pub const RAW_MESSAGE: &str = "Symfony\\Component\\Mime\\RawMessage";
/// `Headers::class`.
pub const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";
/// `HeaderInterface::class`.
pub const HEADER_INTERFACE: &str = "Symfony\\Component\\Mime\\Header\\HeaderInterface";
/// `Address::class`.
pub const ADDRESS: &str = "Symfony\\Component\\Mime\\Address";
/// `AbstractPart::class`.
pub const ABSTRACT_PART: &str = "Symfony\\Component\\Mime\\Part\\AbstractPart";
/// `UnstructuredHeader::class`.
const UNSTRUCTURED_HEADER: &str = "Symfony\\Component\\Mime\\Header\\UnstructuredHeader";

/// `Headers::HEADER_CLASS_MAP` (symfony/mime Header/Headers.php): the
/// header classes by lowercase name; a name with two classes maps to
/// both.
fn header_class_map() -> PhpArray {
    let header = |short: &str| Value::from(format!("{MIME}Header\\{short}"));
    let mut map = PhpArray::new();
    map.insert("date", header("DateHeader"));
    map.insert("from", header("MailboxListHeader"));
    map.insert("sender", header("MailboxHeader"));
    map.insert("reply-to", header("MailboxListHeader"));
    map.insert("to", header("MailboxListHeader"));
    map.insert("cc", header("MailboxListHeader"));
    map.insert("bcc", header("MailboxListHeader"));
    map.insert("message-id", header("IdentificationHeader"));
    for name in ["in-reply-to", "references"] {
        map.insert(
            name,
            Value::Array(PhpArray::list([
                header("UnstructuredHeader"),
                header("IdentificationHeader"),
            ])),
        );
    }
    map.insert("return-path", header("PathHeader"));
    map
}

/// `MimeMessageNormalizer`.
#[derive(Debug)]
pub struct MimeMessageNormalizer {
    serializer: LinkSlot,
    normalizer: Component,
    header_class_map: PhpArray,
}

impl MimeMessageNormalizer {
    /// `new MimeMessageNormalizer($normalizer)`: `normalizer` is a
    /// `PropertyNormalizer`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for another component.
    pub fn new(normalizer: Component) -> Result<Self> {
        if normalizer.debug_type() != PROPERTY_NORMALIZER {
            return Err(Error::php(Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer::__construct(): Argument #1 ($normalizer) must be of type {PROPERTY_NORMALIZER}, {} given",
                    normalizer.debug_type()
                ),
                0,
            )));
        }
        Ok(Self {
            serializer: LinkSlot::new(),
            normalizer,
            header_class_map: header_class_map(),
        })
    }

    fn serializer(&self) -> Result<Component> {
        self.serializer.get().ok_or_else(|| {
            Error::php(Thrown::new(
                "Error",
                "Typed property Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer::$serializer must not be accessed before initialization",
                0,
            ))
        })
    }

    fn inner_normalizer(&self) -> Result<&dyn NormalizerInterface> {
        self.normalizer
            .as_normalizer()
            .ok_or_else(|| Error::logic("The property normalizer does not normalize."))
    }

    fn inner_denormalizer(&self) -> Result<&dyn DenormalizerInterface> {
        self.normalizer
            .as_denormalizer()
            .ok_or_else(|| Error::logic("The property normalizer does not denormalize."))
    }

    /// `resolveClass($data, $baseClass, $context)`.
    fn resolve_class(data: &Value, base_class: &str, context: &Context) -> Result<String> {
        let class = data
            .as_array()
            .and_then(|data| php::non_null(data, "class"))
            .cloned()
            .unwrap_or(Value::Null);

        if let Value::String(name) = &class {
            let name = name.to_string_lossy().into_owned();
            if php::is_a(&name, base_class) {
                return Ok(name);
            }
        }
        let given = match &class {
            Value::String(name) => name.to_string_lossy().into_owned(),
            other => other.debug_type(),
        };
        Err(Error::for_unexpected_data_type(
            format!("Expected a subclass of \"{base_class}\", got \"{given}\"."),
            data,
            &[base_class],
            deserialization_path(context).as_deref(),
            false,
        ))
    }
}

/// `$type` given to `denormalize()`: a string.
fn type_name(value: &Value) -> Result<String> {
    match value {
        Value::String(name) => Ok(name.to_string_lossy().into_owned()),
        other => Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\Serializer\\Serializer::denormalize(): Argument #2 ($type) must be of type string, {} given",
                other.debug_type()
            ),
            0,
        ))),
    }
}

impl SupportedTypesInterface for MimeMessageNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        [
            RAW_MESSAGE,
            HEADERS,
            HEADER_INTERFACE,
            ADDRESS,
            ABSTRACT_PART,
        ]
        .into_iter()
        .map(|class| (class.to_owned(), Some(true)))
        .collect()
    }
}

impl SerializerAwareInterface for MimeMessageNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer.clone());
        if let Some(aware) = self.normalizer.as_serializer_aware() {
            aware.set_serializer(serializer);
        }
    }
}

impl NormalizerInterface for MimeMessageNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        if php::value_instance_of(data, HEADERS) {
            let serializer = self.serializer()?;
            let Some(normalizer) = serializer.as_normalizer() else {
                return Err(Error::logic("The serializer does not normalize."));
            };
            let headers = data
                .as_object()
                .and_then(|object| match object.property_store() {
                    Some(store) => store.get("headers"),
                    None => object.properties().get(&Key::from("headers")).cloned(),
                })
                .unwrap_or(Value::Null);
            let mut ret = PhpArray::new();
            for (name, header) in php::iterate(&headers).map_err(Error::php)? {
                let key = Key::from_value(&name).unwrap_or_else(|| Key::from(""));
                ret.insert(key, normalizer.normalize(&header, format, context)?);
            }
            return Ok(Value::Array(ret));
        }

        let mut ret = self.inner_normalizer()?.normalize(data, format, context)?;

        let class = data
            .as_object()
            .map_or_default(|object| object.class().to_owned());
        if php::value_instance_of(data, ABSTRACT_PART)
            && let Value::Array(array) = &mut ret
        {
            array.insert("class", Value::from(class.as_str()));
            for key in ["seekable", "cid", "handle"] {
                array.remove(&Key::from(key));
            }
        }

        if php::value_instance_of(data, RAW_MESSAGE)
            && let Value::Array(array) = &mut ret
        {
            array.insert("class", Value::from(class.as_str()));

            if array.get(&Key::from("message")).is_some_and(Value::is_null) {
                array.remove(&Key::from("message"));
            }
        }

        Ok(ret)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok([
            RAW_MESSAGE,
            HEADERS,
            HEADER_INTERFACE,
            ADDRESS,
            ABSTRACT_PART,
        ]
        .iter()
        .any(|class| php::value_instance_of(data, class)))
    }
}

impl DenormalizerInterface for MimeMessageNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let mut data = data;
        let mut ty = ty.to_owned();
        if ty == HEADERS {
            let serializer = self.serializer()?;
            let Some(denormalizer) = serializer.as_denormalizer() else {
                return Err(Error::logic("The serializer does not denormalize."));
            };
            let mut ret = Vec::new();
            for (_, headers) in php::iterate(&data).map_err(Error::php)? {
                for (_, header) in php::iterate(&headers).map_err(Error::php)? {
                    let name = header
                        .as_array()
                        .and_then(|header| header.get(&Key::from("name")))
                        .map_or_default(|name| {
                            php2rs_compatibility_tools::value::ops::to_string(name).map_or_else(
                                |_| String::new(),
                                |s| s.to_string_lossy().to_lowercase(),
                            )
                        });
                    let class = self
                        .header_class_map
                        .get(&Key::from(name.as_str()))
                        .cloned()
                        .unwrap_or_else(|| Value::from(UNSTRUCTURED_HEADER));
                    ret.push(denormalizer.denormalize(
                        header,
                        &type_name(&class)?,
                        format,
                        context,
                    )?);
                }
            }

            return php::new_instance_args(HEADERS, &PhpArray::list(ret))
                .map(Value::Object)
                .map_err(Error::php);
        }

        if ty == ABSTRACT_PART {
            ty = Self::resolve_class(&data, ABSTRACT_PART, context)?;
            if let Value::Array(array) = &mut data {
                array.remove(&Key::from("class"));
                let headers = array
                    .get(&Key::from("headers"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let serializer = self.serializer()?;
                let Some(denormalizer) = serializer.as_denormalizer() else {
                    return Err(Error::logic("The serializer does not denormalize."));
                };
                array.insert(
                    "headers",
                    denormalizer.denormalize(headers, HEADERS, format, context)?,
                );
            }
        } else if ty == RAW_MESSAGE && !matches!(data, Value::Array(_)) {
            // a raw message is a string, an iterable of strings or a resource
            return php::new_instance_args(RAW_MESSAGE, &PhpArray::list([data]))
                .map(Value::Object)
                .map_err(Error::php);
        } else if matches!(data, Value::Array(_)) && php::is_a(&ty, RAW_MESSAGE) {
            if ty == RAW_MESSAGE
                && data
                    .as_array()
                    .is_some_and(|array| array.get(&Key::from("class")).is_some())
            {
                ty = Self::resolve_class(&data, RAW_MESSAGE, context)?;
            }

            if let Value::Array(array) = &mut data {
                array.remove(&Key::from("class"));
            }
        }

        self.inner_denormalizer()?
            .denormalize(data, &ty, format, context)
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::is_a(ty, RAW_MESSAGE) || ty == HEADERS || ty == ABSTRACT_PART)
    }
}

impl SerializerComponent for MimeMessageNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}
