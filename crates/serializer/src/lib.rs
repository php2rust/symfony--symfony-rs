//! Port of the symfony/serializer component: turns object graphs into
//! arrays and scalars (normalization) and back (denormalization), and
//! encodes them into formats.
//!
//! PHP's serializer passes objects that implement some of its
//! interfaces; here each such object is a [`SerializerComponent`] that
//! answers which interfaces it implements ([`SerializerComponent::as_normalizer`],
//! ...), so the [`Serializer`] tests them as PHP's `instanceof` does.
//! Data are PHP values ([`php2rs_compatibility_tools::value::Value`]) and contexts PHP arrays
//! ([`Context`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer SerializerInterface.php SerializerAwareInterface.php SerializerAwareTrait.php

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "dependency-injection")]
pub mod cache_warmer;
#[cfg(feature = "console")]
pub mod command;
mod component_methods;
pub mod component_object;
pub mod context;
#[cfg(feature = "data-collector")]
pub mod data_collector;
#[cfg(feature = "data-collector")]
pub mod debug;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod encoder;
pub mod exception;
pub mod extractor;
#[cfg(feature = "http-kernel")]
pub mod http_kernel;
pub mod mapping;
#[cfg(feature = "mime")]
pub mod mime;
pub mod name_converter;
pub mod name_converter_object;
pub mod normalizer;
pub mod object_component;
pub mod php;
pub mod property_info;
pub mod serializer;
#[cfg(feature = "uid")]
pub mod uid;

use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, Weak};

pub use exception::{Error, Result};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
pub use serializer::Serializer;

use crate::encoder::{DecoderInterface, EncoderInterface};
use crate::normalizer::abstract_object_normalizer::AbstractObjectNormalizer;
use crate::normalizer::{
    DenormalizerAwareInterface, DenormalizerInterface, NormalizerAwareInterface,
    NormalizerInterface,
};

/// A `$context` array: the options of one call.
pub type Context = PhpArray;

/// `SerializerInterface`.
pub trait SerializerInterface: Send + Sync {
    /// `serialize($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `NotEncodableValueException`, `UnsupportedFormatException` and
    /// what the normalizers throw.
    fn serialize(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString>;

    /// `deserialize($data, $type, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `NotEncodableValueException`, `UnsupportedFormatException` and
    /// what the denormalizers throw.
    fn deserialize(&self, data: &Value, ty: &str, format: &str, context: &Context)
    -> Result<Value>;
}

/// An object of the component: a normalizer, an encoder, a serializer, or
/// one of the classes users write. It says which of the component's
/// interfaces it implements, as `instanceof` would.
pub trait SerializerComponent: Send + Sync + fmt::Debug {
    /// `get_debug_type($this)`: the class name.
    fn debug_type(&self) -> String;

    /// `$this instanceof NormalizerInterface`.
    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        None
    }

    /// `$this instanceof DenormalizerInterface`.
    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        None
    }

    /// `$this instanceof SerializerInterface`.
    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        None
    }

    /// `$this instanceof EncoderInterface`.
    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        None
    }

    /// `$this instanceof DecoderInterface`.
    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        None
    }

    /// `$this instanceof SerializerAwareInterface`.
    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        None
    }

    /// `$this instanceof NormalizerAwareInterface`.
    fn as_normalizer_aware(&self) -> Option<&dyn NormalizerAwareInterface> {
        None
    }

    /// `$this instanceof DenormalizerAwareInterface`.
    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        None
    }

    /// `method_exists($this, 'shutdown')`: a serializer that releases its
    /// normalizers and encoders when the kernel shuts down.
    fn as_shutdown(&self) -> Option<&Serializer> {
        None
    }

    /// `method_exists($this, 'reset')`: an object normalizer, which
    /// forgets the attributes of the classes.
    fn as_resettable(&self) -> Option<&AbstractObjectNormalizer> {
        None
    }

    /// `$this->defaultContext`, for a class that has one (what reflection
    /// reads of it: the context the constructor merged).
    fn default_context(&self) -> Option<PhpArray> {
        None
    }

    /// `$this instanceof $class` for another class or interface the
    /// object declares (a user interface, `CacheableSupportsMethodInterface`,
    /// ...); the component's interfaces are the `as_*` methods.
    fn instance_of(&self, class: &str) -> bool {
        let _ = class;
        false
    }
}

/// A shared component object.
pub type Component = Arc<dyn SerializerComponent>;

/// A reference to a component another one holds: strong when user code
/// gave it (`setSerializer($serializer)`), weak when a [`Serializer`]
/// gives itself to its own normalizers (PHP collects that cycle; Rust
/// does not).
#[derive(Debug, Clone)]
pub enum Link {
    Strong(Component),
    Weak(Weak<dyn SerializerComponent>),
}

impl Link {
    /// The component, if it is still alive.
    pub fn get(&self) -> Option<Component> {
        match self {
            Self::Strong(component) => Some(component.clone()),
            Self::Weak(weak) => weak.upgrade(),
        }
    }
}

impl From<Component> for Link {
    fn from(component: Component) -> Self {
        Self::Strong(component)
    }
}

/// A slot for a [`Link`] set after construction (the `*AwareTrait`
/// properties).
#[derive(Debug, Default)]
pub struct LinkSlot(RwLock<Option<Link>>);

impl LinkSlot {
    /// An empty slot.
    pub const fn new() -> Self {
        Self(RwLock::new(None))
    }

    /// Stores `link`.
    pub fn set(&self, link: Link) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(link);
    }

    /// The component, if one was set and is still alive.
    pub fn get(&self) -> Option<Component> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(Link::get)
    }

    /// Whether a component was set (`isset($this->serializer)`).
    pub fn is_set(&self) -> bool {
        self.get().is_some()
    }
}

/// `SerializerAwareInterface`.
pub trait SerializerAwareInterface: Send + Sync {
    /// `setSerializer($serializer)`.
    fn set_serializer(&self, serializer: Link);
}

/// A class name or an object: what `string|object $classOrObject`
/// parameters take.
#[derive(Debug, Clone, Copy)]
pub enum ClassOrObject<'a> {
    Class(&'a str),
    Object(&'a php2rs_compatibility_tools::value::Object),
}

impl ClassOrObject<'_> {
    /// The class name (`$object::class` for an object).
    pub fn class(&self) -> &str {
        match self {
            Self::Class(class) => class.trim_start_matches('\\'),
            Self::Object(object) => object.class(),
        }
    }

    /// `is_a($classOrObject, $class, true)`.
    pub fn is_a(&self, class: &str) -> bool {
        match self {
            Self::Class(own) => php::is_a(own, class),
            Self::Object(object) => php::instance_of(object, class),
        }
    }

    /// Whether this is an object.
    pub const fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }
}
