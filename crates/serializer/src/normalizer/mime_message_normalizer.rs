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

use base64::Engine as _;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value, php_array};

use super::abstract_normalizer::OBJECT_TO_POPULATE;
use super::date_time_zone_normalizer::deserialization_path;
use super::property_normalizer::CLASS as PROPERTY_NORMALIZER;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::php::{self, ArrayExt as _};
use crate::{
    Component, Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent,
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

/// `AbstractMultipartPart::class`.
const ABSTRACT_MULTIPART_PART: &str = "Symfony\\Component\\Mime\\Part\\AbstractMultipartPart";
/// `TextPart::class`.
const TEXT_PART: &str = "Symfony\\Component\\Mime\\Part\\TextPart";
/// `File::class`.
const FILE: &str = "Symfony\\Component\\Mime\\Part\\File";
/// `DateHeader::class`.
const DATE_HEADER: &str = "Symfony\\Component\\Mime\\Header\\DateHeader";

/// `CONTENT_ATTRIBUTES`.
const CONTENT_ATTRIBUTES: [&str; 4] = ["text", "html", "body", "message"];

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

    /// `getHeaderClass($name)`.
    fn get_header_class(&self, name: &str) -> Result<String> {
        let name = name.to_lowercase();
        match self.header_class_map.get(&Key::from(name.as_str())) {
            None => Ok(UNSTRUCTURED_HEADER.to_owned()),
            Some(Value::Array(classes)) => {
                type_name(classes.values().next().unwrap_or(&Value::Null))
            }
            Some(class) => type_name(class),
        }
    }

    /// `$this->serializer->denormalize($data, $type, $format, $context)`.
    fn denormalize_nested(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        self.serializer()?
            .as_denormalizer()
            .ok_or_else(|| Error::logic("The serializer does not denormalize."))?
            .denormalize(data, ty, format, context)
    }

    /// `new Headers(...$ret)` of the headers in `data`.
    fn denormalize_headers(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let mut ret = Vec::new();
        for (_, headers) in php::iterate(data).map_err(Error::php)? {
            for (_, header) in php::iterate(&headers).map_err(Error::php)? {
                let mut header = header;
                let class = if header
                    .as_array()
                    .is_some_and(|header| header.isset("class"))
                {
                    Self::resolve_class(&header, HEADER_INTERFACE, context)?
                } else {
                    let name = header
                        .as_array()
                        .and_then(|header| header.get(&Key::from("name")))
                        .map_or_default(|name| {
                            php2rs_compatibility_tools::value::ops::to_string(name).map_or_else(
                                |_| String::new(),
                                |s| s.to_string_lossy().into_owned(),
                            )
                        });
                    self.get_header_class(&name)?
                };
                if let Value::Array(header) = &mut header {
                    header.unset("class");
                    if php::is_a(&class, DATE_HEADER)
                        && let Some(date) = php::non_null(header, "dateTime").cloned()
                    {
                        header.insert("date", date);
                    }
                }
                ret.push(self.denormalize_nested(header, &class, format, context)?);
            }
        }
        php::new_instance_args(HEADERS, &PhpArray::list(ret))
            .map(Value::Object)
            .map_err(Error::php)
    }

    /// The object of the part class `ty` that `data` fills: its headers,
    /// parts and file body are denormalized and taken out of `data`.
    fn new_part(
        &self,
        data: &mut PhpArray,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Object> {
        data.unset("class");
        let headers = data.get_str("headers").cloned().unwrap_or(Value::Null);
        data.insert(
            "headers",
            self.denormalize_nested(headers, HEADERS, format, context)?,
        );

        for attribute in ["name", "disposition"] {
            if !data.isset(attribute) {
                data.unset(attribute);
            }
        }

        // constructors don't take the properties as arguments, e.g. DataPart splits its content type in two
        let part = php::new_instance_without_constructor(ty).map_err(Error::php)?;
        let set = |name: &str, value: Value| {
            if let Some(store) = part.property_store() {
                store.set(name, value);
            }
        };

        // the types of these private properties cannot be read from the child classes
        if php::instance_of(&part, ABSTRACT_MULTIPART_PART) {
            let mut parts = PhpArray::new();
            if let Some(Value::Array(nested)) = data.get_str("parts").cloned() {
                for (key, nested) in nested.iter() {
                    let nested =
                        self.denormalize_nested(nested.clone(), ABSTRACT_PART, format, context)?;
                    parts.insert(key.clone(), nested);
                }
            }
            set("parts", Value::Array(parts));
            data.unset("parts");
        } else if php::instance_of(&part, TEXT_PART)
            && let Some(body @ Value::Array(_)) = data.get_str("body").cloned()
        {
            set(
                "body",
                self.denormalize_nested(body, FILE, format, context)?,
            );
            data.unset("body");
        }
        Ok(part)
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

/// `base64_decode($data)`, not strict: bytes outside the alphabet are
/// skipped and the padding is not needed.
fn base64_decode(data: &[u8]) -> Vec<u8> {
    use base64::alphabet;
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

    const LENIENT: GeneralPurpose = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_padding_mode(DecodePaddingMode::RequireNone)
            .with_decode_allow_trailing_bits(true),
    );
    let mut data: Vec<u8> = data
        .iter()
        .copied()
        .filter(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
        .collect();
    // a last group of one character holds no whole byte
    if data.len() % 4 == 1 {
        data.pop();
    }
    LENIENT.decode(&data).unwrap_or_default()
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
            (RAW_MESSAGE, true),
            (HEADERS, true),
            (HEADER_INTERFACE, true),
            (ADDRESS, true),
            // depends on the "class" key of the data
            (ABSTRACT_PART, false),
        ]
        .into_iter()
        .map(|(class, cacheable)| (class.to_owned(), Some(cacheable)))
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
            for key in ["seekable", "handle"] {
                array.unset(key);
            }

            if !array.isset("cid") {
                array.unset("cid");
            }
        }

        if php::value_instance_of(data, HEADER_INTERFACE)
            && let Value::Array(array) = &mut ret
            && let Some(object) = data.as_object()
        {
            let name = object
                .call_method("getName", &[])
                .unwrap_or(Ok(Value::Null))
                .map_err(Error::php)?;
            if class != self.get_header_class(&type_name(&name)?)? {
                array.insert("class", Value::from(class.as_str()));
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

        // contents that aren't valid UTF-8 can't be encoded to JSON
        if let Value::Array(array) = &mut ret {
            for attribute in CONTENT_ATTRIBUTES {
                if let Some(Value::String(content)) = array.get_str(attribute)
                    && std::str::from_utf8(content.as_bytes()).is_err()
                {
                    let encoded =
                        base64::engine::general_purpose::STANDARD.encode(content.as_bytes());
                    array.insert(
                        attribute,
                        Value::Array(php_array!["base64" => encoded.as_str()]),
                    );
                }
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
            return self.denormalize_headers(&data, format, context);
        }

        if let Value::Array(array) = &mut data {
            for attribute in CONTENT_ATTRIBUTES {
                let encoded = match array.get_str(attribute) {
                    Some(Value::Array(content)) => content.get_str("base64").cloned(),
                    _ => None,
                };
                if let Some(Value::String(encoded)) = encoded {
                    let content = base64_decode(encoded.as_bytes());
                    array.insert(attribute, Value::String(content.into()));
                }
            }
        }

        let mut context = context.clone();
        if php::is_a(&ty, ABSTRACT_PART) {
            ty = Self::resolve_class(&data, &ty, &context)?;
            if let Value::Array(array) = &mut data {
                let part = self.new_part(array, &ty, format, &context)?;
                context.insert(OBJECT_TO_POPULATE, Value::Object(part));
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
                ty = Self::resolve_class(&data, RAW_MESSAGE, &context)?;
            }

            if let Value::Array(array) = &mut data {
                array.remove(&Key::from("class"));
            }
        }

        self.inner_denormalizer()?
            .denormalize(data, &ty, format, &context)
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::is_a(ty, RAW_MESSAGE)
            || ty == HEADERS
            || ty == ABSTRACT_PART
            || data.as_array().is_some_and(|data| data.isset("class"))
                && php::is_a(ty, ABSTRACT_PART))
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
