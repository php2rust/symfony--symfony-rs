//! A normalizer, encoder or serializer as a PHP object: what a
//! `NormalizableInterface` object's `normalize()` and the services that
//! take a serializer receive.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::{Component, Link, component_methods};

pub(crate) const NAMESPACE: &str = "Symfony\\Component\\Serializer\\";

/// A normalizer, encoder or serializer as a PHP object. User code wraps
/// its own normalizers in one ([`ComponentObject::new`]) to register
/// them as services.
#[derive(Clone)]
pub struct ComponentObject {
    class: String,
    component: Link,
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
            component: Link::Strong(component),
        }
    }

    /// The component as a value.
    pub fn value(component: Component) -> Value {
        Value::new_object(Self::new(component))
    }

    /// The component of `link` as a value, which holds it as `link` does: a
    /// normalizer does not keep the serializer that contains it alive.
    pub(crate) fn linked(link: Link) -> Value {
        let class = link.get().map(|component| component.debug_type());
        Value::new_object(Self {
            class: class.unwrap_or_default(),
            component: link,
        })
    }

    /// The component of a value that holds a `ComponentObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Component> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        object.component.get()
    }
}

impl PhpObject for ComponentObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        self.component.get().map_or_else(Vec::new, |component| {
            component_methods::names(&*component)
                .into_iter()
                .map(str::to_owned)
                .collect()
        })
    }

    /// The methods of the component's interfaces,
    /// `Serializer::shutdown()`, `AbstractObjectNormalizer::reset()`, and
    /// `setSerializer()`, `setNormalizer()` and `setDenormalizer()` of the
    /// aware interfaces the component implements (the method calls a
    /// container adds); the argument is held weakly, as the serializer
    /// gives itself to its components.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let c = &self.component.get()?;
        if let Some(result) = component_methods::call(&**c, name, arguments) {
            return Some(result);
        }
        match name.to_ascii_lowercase().as_str() {
            "shutdown" => {
                c.as_shutdown()?.shutdown();
                return Some(Ok(Value::Null));
            }
            "reset" => {
                c.as_resettable()?.reset();
                return Some(Ok(Value::Null));
            }
            _ => {}
        }
        let (interface, set): (&str, Box<dyn Fn(Link)>) = match name.to_ascii_lowercase().as_str() {
            "setserializer" => {
                let aware = c.as_serializer_aware()?;
                (
                    "SerializerInterface",
                    Box::new(|link| aware.set_serializer(link)),
                )
            }
            "setnormalizer" => {
                let aware = c.as_normalizer_aware()?;
                (
                    "Normalizer\\NormalizerInterface",
                    Box::new(|link| aware.set_normalizer(link)),
                )
            }
            "setdenormalizer" => {
                let aware = c.as_denormalizer_aware()?;
                (
                    "Normalizer\\DenormalizerInterface",
                    Box::new(|link| aware.set_denormalizer(link)),
                )
            }
            _ => return None,
        };
        let argument = arguments.first().unwrap_or(&Value::Null);
        let Some(component) = Self::of(argument) else {
            return Some(Err(Thrown::new(
                "TypeError",
                format!(
                    "{}::{name}(): Argument #1 must be of type {NAMESPACE}{interface}, {} given",
                    self.class,
                    argument.debug_type()
                ),
                0,
            )));
        };
        set(Link::Weak(Arc::downgrade(&component)));
        Some(Ok(Value::Null))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let Some(short) = class
            .get(..NAMESPACE.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(NAMESPACE))
            .and_then(|_| class.get(NAMESPACE.len()..))
        else {
            let component = self.component.get();
            return class.eq_ignore_ascii_case(&self.class)
                || component.is_some_and(|component| component.instance_of(class));
        };
        let Some(c) = self.component.get() else {
            return class.eq_ignore_ascii_case(&self.class);
        };
        match short {
            "SerializerInterface" => c.as_serializer().is_some(),
            "Normalizer\\NormalizerInterface" => c.as_normalizer().is_some(),
            "Normalizer\\DenormalizerInterface" => c.as_denormalizer().is_some(),
            "Encoder\\EncoderInterface" => c.as_encoder().is_some(),
            "Encoder\\DecoderInterface" => c.as_decoder().is_some(),
            "SerializerAwareInterface" => c.as_serializer_aware().is_some(),
            "Normalizer\\NormalizerAwareInterface" => c.as_normalizer_aware().is_some(),
            "Normalizer\\DenormalizerAwareInterface" => c.as_denormalizer_aware().is_some(),
            "Normalizer\\AbstractNormalizer" | "Normalizer\\AbstractObjectNormalizer" => {
                c.as_resettable().is_some()
            }
            _ => class.eq_ignore_ascii_case(&self.class) || c.instance_of(class),
        }
    }
}
