//! Port of Symfony\Component\Messenger\Transport\Serialization\Serializer.php.
//!
//! Encodes an envelope with the Symfony Serializer: the message as the
//! body, in a format (`json` by default), and each class of stamps as an
//! `X-Message-Stamp-<class>` header. The serializer reads the classes of
//! the message and of the stamps with reflection: a message's class is
//! described by its [`ClassInfo`](php2rs_compatibility_tools::value::reflection::ClassInfo) (a
//! [`ClassModel`](super::class_model::ClassModel) for one that the
//! serializer creates), and messenger's stamps by
//! [`stamp_models`](super::stamp_models).
//!
//! `create()` gives no `LockKeyNormalizer`: symfony/lock is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/Serializer.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::reflection::{MethodInfo, Visibility};
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::encoder::xml_encoder::{self, XmlEncoder};
use symfony_serializer::normalizer::{
    ArrayDenormalizer, DateTimeNormalizer, DenormalizerInterface, ObjectNormalizer,
    ObjectNormalizerArgs, abstract_normalizer, abstract_object_normalizer,
};
use symfony_serializer::php::attribute;
use symfony_serializer::{Component, SerializerInterface as SymfonySerializerInterface};

use super::class_model::{ClassModel, ModelObject};
use super::normalizer::{FlattenExceptionNormalizer, MessageStampNormalizer};
use super::{
    MESSENGER_SERIALIZATION_CONTEXT, MessageTypeAwareSerializerInterface, SerializerInterface,
    classes, stamp_models,
};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable, ThrowableInterface};
use crate::stamp::{
    HandledStamp, NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, SerializedMessageStamp,
    SerializerStamp, Stamp, ValidationStamp, stamp_as,
};

const STAMP_HEADER_PREFIX: &str = "X-Message-Stamp-";

/// The context options that hold a callable, or let the XML parser
/// resolve external entities: a decoded `SerializerStamp` drops them.
const CODE_AFFECTING_CONTEXT_OPTIONS: [&str; 4] = [
    abstract_normalizer::CALLBACKS,
    abstract_normalizer::CIRCULAR_REFERENCE_HANDLER,
    abstract_object_normalizer::MAX_DEPTH_HANDLER,
    xml_encoder::LOAD_OPTIONS,
];

/// `AsMessage`.
const AS_MESSAGE: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessage";

/// `Serializer`.
pub struct Serializer {
    inner: Component,
    format: String,
    context: PhpArray,
    stamp_context: PhpArray,
    type_to_class_map: Vec<(String, String)>,
    class_to_type_map: Mutex<HashMap<String, String>>,
}

impl std::fmt::Debug for Serializer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Serializer")
            .field("format", &self.format)
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

/// What decoded a `SerializedMessageStamp` (`self::$decoders`, a
/// `WeakMap` keyed by the stamp): the serializer, its format and
/// context, and the decoded message.
struct Decoder {
    stamp: Weak<dyn crate::stamp::StampInterface>,
    serializer: Component,
    format: String,
    context: PhpArray,
    message: Weak<dyn PhpObject>,
}

static DECODERS: LazyLock<Mutex<Vec<Decoder>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn same_object<T: ?Sized, U: ?Sized>(a: &Arc<T>, b: &Arc<U>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

impl Serializer {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\Serializer";

    /// `new Serializer($serializer, $format, $context, $typeToClassMap)`:
    /// `None` is `Serializer::create()`'s serializer.
    ///
    /// # Errors
    ///
    /// A `TypeError` when `serializer` is not a `SerializerInterface`.
    pub fn new(
        serializer: Option<Component>,
        format: &str,
        context: PhpArray,
        type_to_class_map: Vec<(String, String)>,
    ) -> Result<Self> {
        stamp_models::declare();
        let serializer = match serializer {
            Some(serializer) => serializer,
            None => default_serializer()?,
        };
        if serializer.as_serializer().is_none() {
            return Err(Arc::new(Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\Component\\Messenger\\Transport\\Serialization\\Serializer::__construct(): Argument #1 ($serializer) must be of type ?Symfony\\Component\\Serializer\\SerializerInterface, {} given",
                    serializer.debug_type()
                ),
                0,
            )));
        }
        let mut context = context;
        if !context.contains_key(&MESSENGER_SERIALIZATION_CONTEXT.into()) {
            context.insert(MESSENGER_SERIALIZATION_CONTEXT, Value::Bool(true));
        }
        let class_to_type_map = type_to_class_map
            .iter()
            .map(|(ty, class)| (class.clone(), ty.clone()))
            .collect();
        // stamps have no serialization metadata, so selecting the
        // attributes of the message would encode them empty
        let mut stamp_context = context.clone();
        for key in [
            abstract_normalizer::ATTRIBUTES,
            abstract_normalizer::GROUPS,
            abstract_normalizer::IGNORED_ATTRIBUTES,
        ] {
            stamp_context.remove(&key.into());
        }
        Ok(Self {
            inner: serializer,
            format: format.to_owned(),
            context,
            stamp_context,
            type_to_class_map,
            class_to_type_map: Mutex::new(class_to_type_map),
        })
    }

    /// `Serializer::create()`.
    ///
    /// # Errors
    ///
    /// None in practice: the normalizers it creates are valid.
    pub fn create() -> Result<Self> {
        Self::new(None, "json", PhpArray::new(), Vec::new())
    }

    fn symfony(&self) -> &dyn SymfonySerializerInterface {
        // checked by the constructor
        self.inner
            .as_serializer()
            .unwrap_or_else(|| unreachable!("a SerializerInterface"))
    }

    fn class_of_type<'a>(&'a self, ty: &'a str) -> &'a str {
        self.type_to_class_map
            .iter()
            .find(|(t, _)| t == ty)
            .map_or(ty, |(_, class)| class.as_str())
    }

    fn decode_envelope(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        // a failure keeps the stamps that decode, so that its retries
        // are counted
        let (stamps, stamp_failure) = self.decode_stamps(encoded_envelope);

        let mut encoded_envelope = encoded_envelope.clone();
        // encode() sends a failure under its own class when the envelope
        // it carries has no type: decode that envelope, never a failure
        // built from the body
        if let Some(ty) = header_string(&encoded_envelope, "type")
            && classes::is_a(
                self.class_of_type(&ty),
                ExceptionClass::MessageDecodingFailed(PhpArray::new()).fqcn(),
            )
            .map_err(|thrown| Arc::new(thrown) as Throwable)?
            && let Some(Value::Array(mut headers)) =
                encoded_envelope.get(&"headers".into()).cloned()
        {
            headers.remove(&"type".into());
            encoded_envelope.insert("headers", Value::Array(headers));
        }

        let body = match encoded_envelope.get(&"body".into()) {
            Some(Value::String(body)) if !body.as_bytes().is_empty() => Some(body.clone()),
            _ => None,
        };
        let has_headers = encoded_envelope
            .get(&"headers".into())
            .is_some_and(Value::is_truthy);
        let Some(body) = body.filter(|_| has_headers) else {
            return Ok(wrap(
                &encoded_envelope,
                "Encoded envelope should have at least a \"body\" and some \"headers\", or maybe you should implement your own serializer.",
                0,
                None,
            )
            .with(stamps));
        };

        let Some(ty) = header_string(&encoded_envelope, "type").filter(|t| !t.is_empty()) else {
            return Ok(wrap(
                &encoded_envelope,
                "Encoded envelope does not have a \"type\" header.",
                0,
                None,
            )
            .with(stamps));
        };

        if let Some(failure) = stamp_failure {
            let code = int_code(&failure);
            return Ok(
                wrap(&encoded_envelope, failure.message(), code, Some(failure)).with(stamps),
            );
        }

        let mut context = self.context.clone();
        if let Some(stamp) = stamps
            .iter()
            .rev()
            .find_map(|s| stamp_as::<SerializerStamp>(s))
        {
            context = union(stamp.get_context(), &context);
        }

        let ty = self.class_of_type(&ty).to_owned();
        let message = match self.symfony().deserialize(
            &Value::String(body.clone()),
            &ty,
            &self.format,
            &context,
        ) {
            Ok(Value::Object(message)) => message,
            Ok(other) => {
                let thrown = Thrown::new(
                    "TypeError",
                    format!(
                        "Symfony\\Component\\Messenger\\Envelope::__construct(): Argument #1 ($message) must be of type object, {} given",
                        other.value_name()
                    ),
                    0,
                );
                return Ok(failure_envelope(&encoded_envelope, Arc::new(thrown)).with(stamps));
            }
            Err(error) => {
                return Ok(
                    failure_envelope(&encoded_envelope, serializer_throwable(&error)).with(stamps),
                );
            }
        };

        let serialized_message_stamp: Stamp = Arc::new(SerializedMessageStamp::new(
            body.to_string_lossy().into_owned(),
        ));
        self.remember(&serialized_message_stamp, &message);
        let mut stamps = stamps;
        stamps.push(serialized_message_stamp);
        Ok(Envelope::new(message, stamps))
    }

    /// `self::$decoders[$serializedMessageStamp] = [$this, WeakReference::create($message)]`.
    fn remember(&self, stamp: &Stamp, message: &Object) {
        let mut decoders = DECODERS.lock().unwrap_or_else(PoisonError::into_inner);
        decoders.retain(|d| d.stamp.strong_count() > 0);
        decoders.push(Decoder {
            stamp: Arc::downgrade(stamp),
            serializer: Arc::clone(&self.inner),
            format: self.format.clone(),
            context: self.context.clone(),
            message: Arc::downgrade(message),
        });
    }

    /// Whether the body of `stamp` is what this serializer would encode
    /// for `message`: the stamp was decoded from it, by a serializer that
    /// encodes as this one.
    fn can_reuse(&self, stamp: &Stamp, message: &Object) -> bool {
        let decoders = DECODERS.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(decoder) = decoders.iter().find(|d| {
            d.stamp
                .upgrade()
                .is_some_and(|known| same_object(&known, stamp))
        }) else {
            // no decoder: the stamp was made by hand, its body is used
            return true;
        };
        decoder
            .message
            .upgrade()
            .is_some_and(|decoded| same_object(&decoded, message))
            && Arc::ptr_eq(&decoder.serializer, &self.inner)
            && decoder.format == self.format
            && Value::Array(decoder.context.clone()).identical(&Value::Array(self.context.clone()))
    }

    fn encode_envelope(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut context = self.context.clone();
        if let Some(stamp) = envelope.last_of::<SerializerStamp>(SerializerStamp::CLASS) {
            context = union(stamp.get_context(), &context);
        }

        let serialized_message_stamp = envelope
            .last(SerializedMessageStamp::CLASS)
            .filter(|stamp| self.can_reuse(stamp, envelope.get_message()));

        // A decode failure keeps the original encoded envelope: re-emit
        // its body as-is instead of serializing the exception, which
        // cannot be decoded back
        let failure = (&**envelope.get_message() as &dyn PhpObject)
            .downcast_ref::<MessengerException>()
            .and_then(MessengerException::encoded_envelope);
        let failure_body = failure.and_then(|encoded| match encoded.get(&"body".into()) {
            Some(Value::String(body)) => Some(body.clone()),
            _ => None,
        });
        // the original headers describe the original body, so they win
        // for "type" and "Content-Type"
        let failure_headers = match (failure, &failure_body) {
            (Some(encoded), Some(_)) => match encoded.get(&"headers".into()) {
                Some(Value::Array(headers)) => headers.clone(),
                _ => PhpArray::new(),
            },
            _ => PhpArray::new(),
        };

        if failure.is_some() && failure_body.is_none() {
            // the exception itself is encoded: the frames of its stack
            // trace hold the arguments of every call, which can reference
            // the whole object graph
            let mut ignored = match context.get(&abstract_normalizer::IGNORED_ATTRIBUTES.into()) {
                Some(Value::Array(ignored)) => ignored.clone(),
                _ => PhpArray::new(),
            };
            ignored.push(Value::from("trace")).ok();
            context.insert(
                abstract_normalizer::IGNORED_ATTRIBUTES,
                Value::Array(ignored),
            );
        }

        let mut envelope = envelope.without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE);

        // handler results are for synchronous callers: retries only need
        // the names of the handlers that already ran
        let handled = envelope.all_of(HandledStamp::CLASS).to_vec();
        if !handled.is_empty() {
            let names: Vec<Stamp> = handled
                .iter()
                .filter_map(|s| stamp_as::<HandledStamp>(s))
                .map(|s| Arc::new(HandledStamp::new(Value::Null, s.get_handler_name())) as Stamp)
                .collect();
            envelope = envelope.without_all(HandledStamp::CLASS).with(names);
        }

        let mut headers = PhpArray::new();
        let ty = match failure_headers.get(&"type".into()) {
            Some(ty) if !matches!(ty, Value::Null) => ty.clone(),
            _ => Value::from(self.type_of(&envelope)),
        };
        headers.insert("type", ty);
        for (name, value) in self.encode_stamps(&envelope)?.iter() {
            headers.insert(name.clone(), value.clone());
        }
        if failure_body.is_none()
            && let Some(mime_type) = self.mime_type_for_format()
        {
            headers.insert("Content-Type", Value::from(mime_type));
        }
        for (name, value) in failure_headers.iter() {
            if !headers.contains_key(name) {
                headers.insert(name.clone(), value.clone());
            }
        }

        let body = if let Some(body) = failure_body {
            body
        } else if let Some(stamp) = serialized_message_stamp
            .as_ref()
            .and_then(|s| stamp_as::<SerializedMessageStamp>(s))
        {
            PhpString::from(stamp.get_serialized_message().as_str())
        } else {
            let message = message_value(envelope.get_message());
            self.symfony()
                .serialize(&message, &self.format, &context)
                .map_err(|e| serializer_throwable(&e))?
        };

        let mut encoded = PhpArray::new();
        encoded.insert("body", Value::String(body));
        encoded.insert("headers", Value::Array(headers));
        Ok(encoded)
    }

    /// `decodeStamps()`: the stamps of the headers, and why the first one
    /// that did not decode failed.
    fn decode_stamps(&self, encoded_envelope: &PhpArray) -> (Vec<Stamp>, Option<Throwable>) {
        let mut values = Vec::new();
        if let Some(Value::Array(headers)) = encoded_envelope.get(&"headers".into()) {
            for (name, value) in headers.iter() {
                let name = String::from_utf8_lossy(&name.bytes()).into_owned();
                if let Some(class) = name.strip_prefix(STAMP_HEADER_PREFIX) {
                    values.push((class.to_owned(), value.clone()));
                }
            }
        }

        decode_stamp_values(&values, &|class, value| {
            if class == ValidationStamp::CLASS
                && self.format == xml_encoder::FORMAT
                && let Some(decoder) = self.inner.as_decoder()
                && let Some(denormalizer) = self.inner.as_denormalizer()
            {
                let bytes = value
                    .to_php_string()
                    .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
                let data = match decoder.decode(&bytes, &self.format, &self.stamp_context)? {
                    Value::Array(data) => data,
                    Value::Null => PhpArray::new(),
                    other => PhpArray::list([other]),
                };
                return denormalize_xml_validation_stamps(&data, denormalizer, &self.stamp_context);
            }

            let decoded = self.symfony().deserialize(
                value,
                &format!("{class}[]"),
                &self.format,
                &self.stamp_context,
            )?;
            objects_of(&decoded)
        })
    }

    fn encode_stamps(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut headers = PhpArray::new();
        for (class, stamps) in envelope.all() {
            let list = PhpArray::list(
                stamps
                    .iter()
                    .map(|stamp| Value::Object(stamp_models::to_object(stamp))),
            );
            let encoded = self
                .symfony()
                .serialize(&Value::Array(list), &self.format, &self.stamp_context)
                .map_err(|e| serializer_throwable(&e))?;
            headers.insert(
                format!("{STAMP_HEADER_PREFIX}{class}"),
                Value::String(encoded),
            );
        }
        Ok(headers)
    }

    fn mime_type_for_format(&self) -> Option<&'static str> {
        match self.format.as_str() {
            "json" => Some("application/json"),
            "xml" => Some("application/xml"),
            "yml" | "yaml" => Some("application/yaml"),
            "csv" => Some("text/csv"),
            _ => None,
        }
    }

    /// `getTypeFromEnvelope()`: the type map, else the
    /// `serializedTypeName` of an `#[AsMessage]` of the class, its parents
    /// or its interfaces, else the class.
    fn type_of(&self, envelope: &Envelope) -> String {
        let message_class = envelope.get_message().class().to_owned();
        let mut map = self
            .class_to_type_map
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(ty) = map.get(&message_class) {
            return ty.clone();
        }
        let info = envelope
            .get_message()
            .class_info()
            .cloned()
            .or_else(|| symfony_serializer::php::class_info(&message_class));
        let mut ancestry = vec![message_class.clone()];
        if let Some(info) = info {
            for class in info.parents.iter().chain(&info.interfaces) {
                if !ancestry.contains(class) {
                    ancestry.push(class.clone());
                }
            }
        }
        let ty = ancestry
            .iter()
            .find_map(|class| serialized_type_name(class))
            .unwrap_or_else(|| message_class.clone());
        map.insert(message_class, ty.clone());
        ty
    }
}

/// `Serializer::decodeStampValues()` (internal): the stamps of an envelope
/// read from a transport, from their encoded values by stamp class, and
/// why the first one that did not decode failed. `decode` gives the
/// objects of a class.
pub(super) fn decode_stamp_values(
    values: &[(String, Value)],
    decode: &dyn Fn(&str, &Value) -> symfony_serializer::Result<Vec<Object>>,
) -> (Vec<Stamp>, Option<Throwable>) {
    let mut stamps = Vec::new();
    let mut failure: Option<Throwable> = None;
    for (class, value) in values {
        match decode_stamp_value(class, value, decode) {
            Ok(decoded) => stamps.extend(decoded),
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }

    let stamps = stamps
        .into_iter()
        .map(|stamp| {
            if let Some(serializer_stamp) = stamp_as::<SerializerStamp>(&stamp) {
                let mut context = serializer_stamp.get_context().clone();
                for key in CODE_AFFECTING_CONTEXT_OPTIONS {
                    context.remove(&key.into());
                }
                return Arc::new(SerializerStamp::new(context)) as Stamp;
            }
            if let Some(validation_stamp) = stamp_as::<ValidationStamp>(&stamp)
                && let Value::Array(groups) = validation_stamp.get_groups()
                && let Some(sequence) = group_sequence(groups)
            {
                // without type information, a GroupSequence decodes as an
                // array
                return Arc::new(ValidationStamp::new(sequence)) as Stamp;
            }
            stamp
        })
        .collect();
    (stamps, failure)
}

fn decode_stamp_value(
    class: &str,
    value: &Value,
    decode: &dyn Fn(&str, &Value) -> symfony_serializer::Result<Vec<Object>>,
) -> std::result::Result<Vec<Stamp>, Throwable> {
    let failed = |message: String, code: i64, previous: Option<Throwable>| -> Throwable {
        let mut exception = MessengerException::new(
            ExceptionClass::MessageDecodingFailed(PhpArray::new()),
            message,
        )
        .with_code(code);
        if let Some(previous) = previous {
            exception = exception.with_previous(previous);
        }
        Arc::new(exception)
    };
    if !is_subclass_of(class, STAMP_INTERFACE)? {
        return Err(failed(
            format!("Could not decode stamp: \"{class}\" is not a \"{STAMP_INTERFACE}\"."),
            0,
            None,
        ));
    }
    // encoding strips these stamps, so they never come from a transport
    if is_subclass_of(class, NON_SENDABLE_STAMP_INTERFACE)? {
        return Ok(Vec::new());
    }
    let objects = decode(class, value).map_err(|error| {
        if error.is_serializer_exception() {
            let previous = serializer_throwable(&error);
            failed(
                format!("Could not decode stamp: {}", error.get_message()),
                int_code(&previous),
                Some(previous),
            )
        } else {
            serializer_throwable(&error)
        }
    })?;
    let mut stamps = Vec::new();
    for object in objects {
        match stamp_models::from_object(&object) {
            Ok(Some(stamp)) => stamps.push(stamp),
            Ok(None) => {}
            Err(thrown) => return Err(Arc::new(thrown)),
        }
    }
    Ok(stamps)
}

/// `Serializer::denormalizeXmlValidationStamps()` (internal): the XML
/// encoder decodes a list of one group as the group itself, and an empty
/// list as an empty string.
pub(super) fn denormalize_xml_validation_stamps(
    data: &PhpArray,
    denormalizer: &dyn DenormalizerInterface,
    context: &PhpArray,
) -> symfony_serializer::Result<Vec<Object>> {
    let mut stamps = Vec::new();
    for (_, stamp_data) in data.iter() {
        let groups = match stamp_data {
            Value::Array(stamp_data) => stamp_data.get(&"groups".into()).cloned(),
            _ => None,
        };
        if let Some(Value::String(groups)) = groups {
            let list = if groups.as_bytes().is_empty() {
                PhpArray::new()
            } else {
                PhpArray::list([Value::String(groups)])
            };
            let stamp = ModelObject::with_properties(
                ClassModel::of(ValidationStamp::CLASS).unwrap_or_else(|| unreachable!("declared")),
                &PhpArray::from_iter([(Key::from("groups"), Value::Array(list))]),
            );
            stamps.push(Arc::new(stamp) as Object);
        } else {
            let stamp = denormalizer.denormalize(
                stamp_data.clone(),
                ValidationStamp::CLASS,
                Some(xml_encoder::FORMAT),
                context,
            )?;
            stamps.extend(objects_of(&PhpArray::list([stamp]).into())?);
        }
    }
    Ok(stamps)
}

/// The `serializedTypeName` of the first `#[AsMessage]` of `class` that
/// has one.
fn serialized_type_name(class: &str) -> Option<String> {
    let attributes = attribute::get(class);
    attributes
        .class
        .iter()
        .filter(|a| {
            a.name
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(AS_MESSAGE)
        })
        .find_map(|a| {
            let named = a.arguments.get(&"serializedTypeName".into());
            let positional = a.arguments.get(&Key::Int(1));
            match named.or(positional) {
                Some(Value::String(name)) if !name.as_bytes().is_empty() => {
                    Some(name.to_string_lossy().into_owned())
                }
                _ => None,
            }
        })
}

/// `$a + $b` on arrays.
fn union(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut result = a.clone();
    result.union(b);
    result
}

/// `$encodedEnvelope['headers'][$name]` when it is a string.
fn header_string(encoded_envelope: &PhpArray, name: &str) -> Option<String> {
    match encoded_envelope.get(&"headers".into()) {
        Some(Value::Array(headers)) => match headers.get(&name.into()) {
            Some(Value::String(value)) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        },
        _ => None,
    }
}

/// `is_subclass_of($class, $parent)` (autoloads `$class`).
fn is_subclass_of(class: &str, parent: &str) -> std::result::Result<bool, Throwable> {
    if class.trim_start_matches('\\').eq_ignore_ascii_case(parent) {
        return Ok(false);
    }
    classes::is_a(class, parent).map_err(|thrown| Arc::new(thrown) as Throwable)
}

/// `(int) $e->getCode()`.
fn int_code(throwable: &Throwable) -> i64 {
    php2rs_compatibility_tools::value::ops::to_int(&throwable.code())
}

/// `MessageDecodingFailedException::wrap($encodedEnvelope, $message, $code, $previous)`.
fn wrap(
    encoded: &PhpArray,
    message: impl Into<PhpString>,
    code: i64,
    previous: Option<Throwable>,
) -> Envelope {
    let mut exception = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(encoded.clone()),
        message,
    )
    .with_code(code);
    if let Some(previous) = previous {
        exception = exception.with_previous(previous);
    }
    Envelope::new(Arc::new(exception), Vec::new())
}

/// `wrap($encodedEnvelope, 'Could not decode message: '.$e->getMessage(), (int) $e->getCode(), $e)`.
fn failure_envelope(encoded: &PhpArray, error: Throwable) -> Envelope {
    let message = format!(
        "Could not decode message: {}",
        error.message().to_string_lossy()
    );
    let code = int_code(&error);
    wrap(encoded, message, code, Some(error))
}

/// A serializer error as the exception PHP throws: an
/// `ExceptionInterface` of symfony/serializer (or the PHP error it
/// wraps), with the class hierarchy of its class.
fn serializer_throwable(error: &symfony_serializer::Error) -> Throwable {
    Arc::new(SerializerError {
        thrown: error.to_thrown(),
        error: error.clone(),
    })
}

/// An exception of symfony/serializer.
#[derive(Debug)]
struct SerializerError {
    error: symfony_serializer::Error,
    thrown: Thrown,
}

impl ThrowableInterface for SerializerError {
    fn class(&self) -> String {
        self.thrown.class.clone()
    }

    fn message(&self) -> PhpString {
        self.thrown.message.clone()
    }

    fn code(&self) -> Value {
        ThrowableInterface::code(&self.thrown)
    }

    fn previous(&self) -> Option<Throwable> {
        match self.error.get_previous() {
            Some(previous) => Some(serializer_throwable(previous)),
            None => ThrowableInterface::previous(&self.thrown),
        }
    }

    fn is_a(&self, class: &str) -> bool {
        self.error.is_a(class) || ThrowableInterface::is_a(&self.thrown, class)
    }

    fn as_flatten_throwable(&self) -> &dyn symfony_error_handler::Throwable {
        &self.thrown
    }
}

/// The objects of a denormalized list.
pub(super) fn objects_of(value: &Value) -> symfony_serializer::Result<Vec<Object>> {
    let Value::Array(items) = value else {
        return Err(symfony_serializer::Error::unexpected_value(format!(
            "Expected an array of objects, \"{}\" given.",
            value.value_name()
        )));
    };
    Ok(items
        .values()
        .filter_map(|v| v.as_object().cloned())
        .collect())
}

/// `new GroupSequence((array) $groups['groups'])`, as a value.
fn group_sequence(groups: &PhpArray) -> Option<Value> {
    #[cfg(feature = "validator")]
    {
        let list = match groups.get(&"groups".into())? {
            Value::Null => return None,
            Value::Array(list) => Value::Array(list.clone()),
            other => Value::Array(PhpArray::list([other.clone()])),
        };
        let cascade = groups
            .get(&"cascadeCurrentGroup".into())
            .is_some_and(Value::is_truthy);
        symfony_validator::constraints::group_sequence::GroupSequence::from_value(&list)
            .map(|sequence| Value::Object(Arc::new(sequence.with_cascade_current_group(cascade))))
    }
    #[cfg(not(feature = "validator"))]
    {
        let _ = groups;
        None
    }
}

/// The message as the value the serializer normalizes: a
/// `MessageDecodingFailedException` as an exception object with its
/// getters.
pub(super) fn message_value(message: &Object) -> Value {
    if let Some(exception) = (&**message as &dyn PhpObject).downcast_ref::<MessengerException>() {
        return Value::Object(Arc::new(exception_object(exception)));
    }
    Value::Object(Arc::clone(message))
}

/// A `MessageDecodingFailedException` as the serializer reads it: the
/// getters of `\Exception` and the public `$encodedEnvelope`. Rust
/// exceptions have no file, line or trace: `""`, `0` and `"#0 {main}"`.
fn exception_object(exception: &MessengerException) -> ModelObject {
    static MODEL: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
        let model = ClassModel::new(exception_class()).property(
            Visibility::Public,
            "array",
            "encodedEnvelope",
        );
        let mut model = model;
        for (method, ty, property) in [
            ("getMessage", "string", "message"),
            ("getCode", "", "code"),
            ("getFile", "string", "file"),
            ("getLine", "int", "line"),
            ("getTrace", "array", "trace"),
            ("getPrevious", "?Throwable", "previous"),
            ("getTraceAsString", "string", "traceAsString"),
        ] {
            let property = property.to_owned();
            let mut method = MethodInfo::new(method);
            if !ty.is_empty() {
                method = method.returns(ty);
            }
            model = model.method(method, move |this, _| Ok(this.get(&property)));
        }
        Arc::new(model)
    });
    let object = ModelObject::new(Arc::clone(&MODEL));
    object.set("message", Value::String(exception.message()));
    object.set("code", exception.code());
    object.set("file", Value::from(""));
    object.set("line", Value::Int(0));
    object.set("trace", Value::Array(PhpArray::new()));
    object.set(
        "previous",
        exception
            .previous()
            .map_or(Value::Null, |p| Value::String(p.message())),
    );
    object.set("traceAsString", Value::from("#0 {main}"));
    object.set(
        "encodedEnvelope",
        Value::Array(exception.encoded_envelope().cloned().unwrap_or_default()),
    );
    object
}

fn exception_class() -> &'static str {
    ExceptionClass::MessageDecodingFailed(PhpArray::new()).fqcn()
}

/// `Serializer::create()->serializer`.
fn default_serializer() -> Result<Component> {
    let property_type_extractor =
        Arc::new(symfony_property_info::extractor::ReflectionExtractor::default());
    let object_normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(property_type_extractor),
        ..ObjectNormalizerArgs::default()
    })
    .map_err(|e| serializer_throwable(&e))?;
    #[cfg_attr(
        not(feature = "lock"),
        expect(unused_mut, reason = "lock adds a normalizer")
    )]
    let mut normalizers: Vec<Component> = vec![
        Arc::new(FlattenExceptionNormalizer::new()),
        Arc::new(MessageStampNormalizer::new()),
        Arc::new(DateTimeNormalizer::new(&PhpArray::new())),
        Arc::new(ArrayDenormalizer::new()),
        Arc::new(object_normalizer),
    ];
    #[cfg(feature = "lock")]
    normalizers.insert(
        0,
        Arc::new(symfony_lock::serializer::LockKeyNormalizer::new()),
    );
    let encoders: Vec<Component> = vec![
        Arc::new(XmlEncoder::new(&PhpArray::new())),
        Arc::new(JsonEncoder::default()),
    ];
    let serializer = symfony_serializer::Serializer::new(normalizers, encoders, PhpArray::new())
        .map_err(|e| serializer_throwable(&e))?;
    Ok(serializer)
}

impl SerializerInterface for Serializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        self.decode_envelope(encoded_envelope)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        self.encode_envelope(envelope)
    }

    fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
        Some(self)
    }
}

impl MessageTypeAwareSerializerInterface for Serializer {
    fn get_message_type(
        &self,
        encoded_envelope: &PhpArray,
        trigger_deprecation: bool,
    ) -> Option<String> {
        if trigger_deprecation {
            super::message_type_deprecation(&format!("{}::getMessageType", Self::CLASS));
        }

        header_string(encoded_envelope, "type").map(|ty| self.class_of_type(&ty).to_owned())
    }
}
