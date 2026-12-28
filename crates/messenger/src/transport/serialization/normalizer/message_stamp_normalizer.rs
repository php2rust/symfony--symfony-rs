//! Port of Symfony\Component\Messenger\Transport\Serialization\Normalizer\MessageStampNormalizer.php:
//! the messages held by the `ChainStamp`, `DispatchOnFailureStamp` and
//! `FailedMessageStamp` of an envelope.
//!
//! Each message is normalized with its class, and when it is wrapped in an
//! envelope, with the stamps of that envelope and their classes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/Normalizer/MessageStampNormalizer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use symfony_serializer::encoder::xml_encoder;
use symfony_serializer::exception::Error;
use symfony_serializer::normalizer::{
    DenormalizerAwareInterface, DenormalizerInterface, NormalizerAwareInterface,
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Component, Context, Link, LinkSlot, Result, SerializerComponent};

use super::super::serializer::{
    decode_stamp_values, denormalize_xml_validation_stamps, message_value, objects_of,
};
use super::super::stamp_models;
use super::in_messenger_context;
use crate::Envelope;
use crate::exception::{Throwable, to_thrown};
use crate::stamp::{
    ChainStamp, DispatchOnFailureStamp, FailedMessageStamp, NON_SENDABLE_STAMP_INTERFACE,
    ValidationStamp,
};

const CLASSES: [&str; 3] = [
    ChainStamp::CLASS,
    DispatchOnFailureStamp::CLASS,
    FailedMessageStamp::CLASS,
];

/// `MessageStampNormalizer` (final).
#[derive(Debug, Default)]
pub struct MessageStampNormalizer {
    normalizer: LinkSlot,
    denormalizer: LinkSlot,
}

/// The messages of a stamp that this normalizer supports.
enum Held<'a> {
    One(&'a Object),
    List(&'a [Object]),
}

fn held(data: &Value) -> Option<Held<'_>> {
    let object = data.as_object()?;
    if let Some(stamp) = object.downcast_ref::<ChainStamp>() {
        return Some(Held::List(stamp.get_messages()));
    }
    if let Some(stamp) = object.downcast_ref::<DispatchOnFailureStamp>() {
        return Some(Held::One(stamp.get_message()));
    }
    object
        .downcast_ref::<FailedMessageStamp>()
        .map(|stamp| Held::One(stamp.get_message()))
}

fn not_valid(ty: &str) -> Error {
    Error::not_normalizable(format!("The data is not a valid \"{ty}\" representation."))
}

fn error(throwable: &Throwable) -> Error {
    Error::php(to_thrown(throwable))
}

/// `toList($data, $type, $format)`: the XML encoder decodes a list of one
/// item as the item itself, and an empty list as an empty string.
fn to_list(data: Option<&Value>, ty: &str, format: Option<&str>) -> Result<PhpArray> {
    let is_xml = format == Some(xml_encoder::FORMAT);
    match data {
        Some(Value::Array(data)) if !is_xml || data.is_list() => Ok(data.clone()),
        Some(Value::Array(data)) => Ok(PhpArray::list([Value::Array(data.clone())])),
        Some(Value::String(data)) if is_xml && data.as_bytes().is_empty() => Ok(PhpArray::new()),
        _ => Err(not_valid(ty)),
    }
}

/// `$data[$name] ?? null` of an array.
fn field<'a>(data: &'a Value, name: &str) -> Option<&'a Value> {
    data.as_array()?.get(&name.into())
}

fn string_field(data: &Value, name: &str) -> Option<String> {
    match field(data, name)? {
        Value::String(value) => Some(value.to_string_lossy().into_owned()),
        _ => None,
    }
}

impl MessageStampNormalizer {
    /// `MessageStampNormalizer::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\Normalizer\\MessageStampNormalizer";

    /// `new MessageStampNormalizer()`.
    pub fn new() -> Self {
        Self::default()
    }

    fn linked_normalizer(&self) -> Result<Component> {
        self.normalizer.get().ok_or_else(|| {
            Error::bad_method_call("Please set a normalizer before calling normalize()!")
        })
    }

    fn linked_denormalizer(&self) -> Result<Component> {
        self.denormalizer.get().ok_or_else(|| {
            Error::bad_method_call("Please set a denormalizer before calling denormalize()!")
        })
    }

    fn normalize_message(
        &self,
        message: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let component = self.linked_normalizer()?;
        let normalizer = component.as_normalizer().ok_or_else(|| {
            Error::bad_method_call("Please set a normalizer before calling normalize()!")
        })?;
        let envelope = Envelope::wrap(Arc::clone(message), Vec::new())
            .without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE);

        let mut stamps = Vec::new();
        for (class, class_stamps) in envelope.all() {
            for stamp in class_stamps {
                let stamp = normalizer.normalize(
                    &Value::Object(stamp_models::to_object(stamp)),
                    format,
                    context,
                )?;
                stamps.push(Value::Array(php_array! {
                    "type" => class.as_str(),
                    "stamp" => stamp,
                }));
            }
        }

        let message =
            normalizer.normalize(&message_value(envelope.get_message()), format, context)?;
        Ok(Value::Array(php_array! {
            "type" => envelope.message_class(),
            "message" => message,
            "stamps" => Value::Array(PhpArray::list(stamps)),
        }))
    }

    /// `denormalizeMessage($data, $type, $format, $context)`; `ty` is the
    /// class of the stamp holding the message.
    fn denormalize_message(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Object> {
        let class = string_field(data, "type")
            .filter(|class| symfony_serializer::php::class_info(class).is_some());
        let (Some(class), Some(message)) = (class, field(data, "message")) else {
            return Err(not_valid(ty));
        };

        let mut stamps_by_class: Vec<(String, PhpArray)> = Vec::new();
        let no_stamps = Value::Array(PhpArray::new());
        let stamps = field(data, "stamps")
            .filter(|stamps| !stamps.is_null())
            .unwrap_or(&no_stamps);
        for stamp in to_list(Some(stamps), ty, format)?.values() {
            let (Some(class), Some(stamp)) = (string_field(stamp, "type"), field(stamp, "stamp"))
            else {
                return Err(not_valid(ty));
            };
            if let Some((_, list)) = stamps_by_class
                .iter_mut()
                .find(|(known, _)| *known == class)
            {
                let _ = list.push(stamp.clone());
            } else {
                stamps_by_class.push((class, PhpArray::list([stamp.clone()])));
            }
        }

        let component = self.linked_denormalizer()?;
        let denormalizer = component.as_denormalizer().ok_or_else(|| {
            Error::bad_method_call("Please set a denormalizer before calling denormalize()!")
        })?;
        let values: Vec<(String, Value)> = stamps_by_class
            .into_iter()
            .map(|(class, list)| (class, Value::Array(list)))
            .collect();
        let (stamps, failure) = decode_stamp_values(&values, &|stamp_class, list| {
            if stamp_class == ValidationStamp::CLASS
                && format == Some(xml_encoder::FORMAT)
                && let Value::Array(list) = list
            {
                return denormalize_xml_validation_stamps(list, denormalizer, context);
            }
            let stamps = denormalizer.denormalize(
                list.clone(),
                &format!("{stamp_class}[]"),
                format,
                context,
            )?;
            objects_of(&stamps)
        });
        if let Some(failure) = failure {
            return Err(error(&failure));
        }

        let Value::Object(message) =
            denormalizer.denormalize(message.clone(), &class, format, context)?
        else {
            return Err(not_valid(ty));
        };

        Ok(if stamps.is_empty() {
            message
        } else {
            Envelope::new(message, stamps).into_object()
        })
    }
}

impl SupportedTypesInterface for MessageStampNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        CLASSES
            .iter()
            .map(|class| ((*class).to_owned(), Some(false)))
            .collect()
    }
}

impl NormalizerInterface for MessageStampNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        match held(data) {
            Some(Held::One(message)) => self.normalize_message(message, format, context),
            Some(Held::List(messages)) => {
                let messages = messages
                    .iter()
                    .map(|message| self.normalize_message(message, format, context))
                    .collect::<Result<Vec<Value>>>()?;
                Ok(Value::Array(php_array! {
                    "messages" => Value::Array(PhpArray::list(messages)),
                }))
            }
            None => Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::getMessage()",
                    data.debug_type()
                ),
                0,
            ))),
        }
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(held(data).is_some() && in_messenger_context(context))
    }
}

impl DenormalizerInterface for MessageStampNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if ty == ChainStamp::CLASS {
            let messages = to_list(field(&data, "messages"), ty, format)?
                .values()
                .map(|message| self.denormalize_message(message, ty, format, context))
                .collect::<Result<Vec<Object>>>()?;
            let stamp = ChainStamp::new(messages).map_err(|e| error(&e))?;

            return Ok(Value::Object(Arc::new(stamp)));
        }

        let message = self.denormalize_message(&data, ty, format, context)?;

        Ok(if ty == DispatchOnFailureStamp::CLASS {
            Value::Object(Arc::new(DispatchOnFailureStamp::new(message)))
        } else {
            Value::Object(Arc::new(FailedMessageStamp::new(message)))
        })
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(CLASSES.contains(&ty) && in_messenger_context(context))
    }
}

impl NormalizerAwareInterface for MessageStampNormalizer {
    fn set_normalizer(&self, normalizer: Link) {
        self.normalizer.set(normalizer);
    }
}

impl DenormalizerAwareInterface for MessageStampNormalizer {
    fn set_denormalizer(&self, denormalizer: Link) {
        self.denormalizer.set(denormalizer);
    }
}

impl SerializerComponent for MessageStampNormalizer {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_normalizer_aware(&self) -> Option<&dyn NormalizerAwareInterface> {
        Some(self)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        Some(self)
    }
}
