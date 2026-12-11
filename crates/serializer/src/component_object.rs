//! A normalizer, encoder or serializer as a PHP object: what a
//! `NormalizableInterface` object's `normalize()` and the services that
//! take a serializer receive.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};

use crate::Component;

const NAMESPACE: &str = "Symfony\\Component\\Serializer\\";

/// A normalizer, encoder or serializer as a PHP object. User code wraps
/// its own normalizers in one ([`ComponentObject::new`]) to register
/// them as services.
#[derive(Clone)]
pub struct ComponentObject {
    class: String,
    component: Component,
}

impl fmt::Debug for ComponentObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ComponentObject {
    /// The component as an object of its class (`debug_type()`).
    pub fn new(component: Component) -> Self {
        Self {
            class: component.debug_type(),
            component,
        }
    }

    /// The component as a value.
    pub fn value(component: Component) -> Value {
        Value::new_object(Self::new(component))
    }

    /// The component of a value that holds a `ComponentObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Component> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.component))
    }

    /// The component.
    pub const fn component(&self) -> &Component {
        &self.component
    }
}

impl PhpObject for ComponentObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let Some(short) = class
            .get(..NAMESPACE.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(NAMESPACE))
            .and_then(|_| class.get(NAMESPACE.len()..))
        else {
            return class.eq_ignore_ascii_case(&self.class) || self.component.instance_of(class);
        };
        let c = &self.component;
        match short {
            "SerializerInterface" => c.as_serializer().is_some(),
            "Normalizer\\NormalizerInterface" => c.as_normalizer().is_some(),
            "Normalizer\\DenormalizerInterface" => c.as_denormalizer().is_some(),
            "Encoder\\EncoderInterface" => c.as_encoder().is_some(),
            "Encoder\\DecoderInterface" => c.as_decoder().is_some(),
            "SerializerAwareInterface" => c.as_serializer_aware().is_some(),
            "Normalizer\\NormalizerAwareInterface" => c.as_normalizer_aware().is_some(),
            "Normalizer\\DenormalizerAwareInterface" => c.as_denormalizer_aware().is_some(),
            _ => class.eq_ignore_ascii_case(&self.class) || c.instance_of(class),
        }
    }
}
