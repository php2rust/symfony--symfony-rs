//! A normalizer, an encoder or a serializer of an application's own class:
//! a PHP object whose methods are called by name.
//!
//! An exception of `supportsEncoding()`, `supportsDecoding()` or
//! `getSupportedTypes()` is not passed on: the answer is then that the
//! object supports nothing.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown, Value};

use crate::component_object::{ComponentObject, NAMESPACE};
use crate::encoder::{DecoderInterface, EncoderInterface};
use crate::normalizer::{
    DenormalizerAwareInterface, DenormalizerInterface, NormalizerAwareInterface,
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use crate::{
    Context, Error, Link, Result, SerializerAwareInterface, SerializerComponent,
    SerializerInterface,
};

/// The interfaces that make an object a component.
const INTERFACES: [&str; 5] = [
    "Normalizer\\NormalizerInterface",
    "Normalizer\\DenormalizerInterface",
    "Encoder\\EncoderInterface",
    "Encoder\\DecoderInterface",
    "SerializerInterface",
];

/// An object of an application's class.
#[derive(Debug)]
pub struct ObjectComponent(Object);

impl ObjectComponent {
    /// The object of `value`, if its class implements an interface of the
    /// component.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let component = Self(value.as_object()?.clone());
        INTERFACES
            .iter()
            .any(|interface| component.implements(interface))
            .then_some(component)
    }

    /// `$object instanceof $interface` (an interface of the component).
    fn implements(&self, interface: &str) -> bool {
        self.0.instance_of(&format!("{NAMESPACE}{interface}"))
    }

    /// The object, if it implements `interface`.
    fn when(&self, interface: &str) -> Option<&Self> {
        self.implements(interface).then_some(self)
    }

    /// `$object->$method(...$arguments)`.
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value> {
        let object = &self.0;
        object
            .call_method(method, arguments)
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{method}()", object.class()),
                    0,
                ))
            })
            .map_err(Error::php)
    }

    /// `$object->$method($link)`. The object gets a weak reference, as the
    /// components of this port do.
    fn set(&self, method: &str, link: Link) {
        // a setter of an aware interface has no result to report
        drop(self.call(method, &[ComponentObject::linked(link)]));
    }
}

fn format_value(format: Option<&str>) -> Value {
    format.map_or(Value::Null, Value::from)
}

fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

impl SupportedTypesInterface for ObjectComponent {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        let Ok(types) = self.call("getSupportedTypes", &[format_value(format)]) else {
            return SupportedTypes::new();
        };
        let cacheable = |value: &Value| (!value.is_null()).then(|| value.is_truthy());
        types
            .as_array()
            .into_iter()
            .flat_map(PhpArray::iter)
            .map(|(ty, value)| {
                let ty = String::from_utf8_lossy(&ty.bytes()).into_owned();
                (ty, cacheable(value))
            })
            .collect()
    }
}

impl NormalizerInterface for ObjectComponent {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let format = format_value(format);
        self.call("normalize", &[data.clone(), format, context.clone().into()])
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let arguments = [data.clone(), format_value(format), context.clone().into()];
        let supports = self.call("supportsNormalization", &arguments)?;
        Ok(supports.is_truthy())
    }
}

impl DenormalizerInterface for ObjectComponent {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let format = format_value(format);
        self.call(
            "denormalize",
            &[data, ty.into(), format, context.clone().into()],
        )
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let format = format_value(format);
        let arguments = [data.clone(), ty.into(), format, context.clone().into()];
        let supports = self.call("supportsDenormalization", &arguments)?;
        Ok(supports.is_truthy())
    }
}

impl EncoderInterface for ObjectComponent {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let arguments = [data.clone(), format.into(), context.clone().into()];
        self.call("encode", &arguments).map(|text| string(&text))
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.call("supportsEncoding", &[format.into(), context.clone().into()])
            .is_ok_and(|supports| supports.is_truthy())
    }

    fn is_context_aware(&self) -> bool {
        self.implements("Encoder\\ContextAwareEncoderInterface")
    }

    fn is_normalization_aware(&self) -> bool {
        self.implements("Encoder\\NormalizationAwareInterface")
    }
}

impl DecoderInterface for ObjectComponent {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        let data = Value::String(PhpString::from(data));
        self.call("decode", &[data, format.into(), context.clone().into()])
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.call("supportsDecoding", &[format.into(), context.clone().into()])
            .is_ok_and(|supports| supports.is_truthy())
    }

    fn is_context_aware(&self) -> bool {
        self.implements("Encoder\\ContextAwareDecoderInterface")
    }
}

impl SerializerInterface for ObjectComponent {
    fn serialize(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let arguments = [data.clone(), format.into(), context.clone().into()];
        self.call("serialize", &arguments).map(|text| string(&text))
    }

    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> Result<Value> {
        let context = context.clone().into();
        self.call(
            "deserialize",
            &[data.clone(), ty.into(), format.into(), context],
        )
    }
}

impl SerializerAwareInterface for ObjectComponent {
    fn set_serializer(&self, serializer: Link) {
        self.set("setSerializer", serializer);
    }
}

impl NormalizerAwareInterface for ObjectComponent {
    fn set_normalizer(&self, normalizer: Link) {
        self.set("setNormalizer", normalizer);
    }
}

impl DenormalizerAwareInterface for ObjectComponent {
    fn set_denormalizer(&self, denormalizer: Link) {
        self.set("setDenormalizer", denormalizer);
    }
}

impl SerializerComponent for ObjectComponent {
    fn debug_type(&self) -> String {
        self.0.class().to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        let object = self.when("Normalizer\\NormalizerInterface")?;
        Some(object)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        let object = self.when("Normalizer\\DenormalizerInterface")?;
        Some(object)
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        let object = self.when("SerializerInterface")?;
        Some(object)
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        let object = self.when("Encoder\\EncoderInterface")?;
        Some(object)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        let object = self.when("Encoder\\DecoderInterface")?;
        Some(object)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        let object = self.when("SerializerAwareInterface")?;
        Some(object)
    }

    fn as_normalizer_aware(&self) -> Option<&dyn NormalizerAwareInterface> {
        let object = self.when("Normalizer\\NormalizerAwareInterface")?;
        Some(object)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        let object = self.when("Normalizer\\DenormalizerAwareInterface")?;
        Some(object)
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }
}
