//! A lazy service of the container (a proxy, `Definition::setLazy(true)`)
//! as a normalizer, encoder or serializer: [`component_of`].
//!
//! PHP's lazy proxy is an object of the service's class, so the serializer
//! that takes it sees its interfaces, and the first method call creates
//! the real service. A container builder creates the real service while
//! no other creation runs, so [`LazyComponent`] answers the interfaces
//! from the proxy and creates the real service on the first call that
//! needs it. The `set*()` calls of the aware interfaces (which PHP makes
//! on the real service at once) are kept and made on it then.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::service_object::{
    ServiceObject, initialize_lazy_object, is_uninitialized_lazy_object,
};

use crate::component_object::ComponentObject;
use crate::encoder::{DecoderInterface, EncoderInterface};
use crate::normalizer::{
    DenormalizerAwareInterface, DenormalizerInterface, NormalizerAwareInterface,
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use crate::object_component::ObjectComponent;
use crate::{
    Component, Context, Error, Link, Result, SerializerAwareInterface, SerializerComponent,
};

const NAMESPACE: &str = "Symfony\\Component\\Serializer\\";

/// The component of a value: a [`ComponentObject`], or a lazy proxy of
/// one (the real component once the proxy is initialized, a
/// [`LazyComponent`] before), or an object of an application's own class.
#[must_use]
pub fn component_of(value: &Value) -> Option<Component> {
    if let Some(component) = ComponentObject::of(value) {
        return Some(component);
    }
    let Some(service) = value.as_object()?.downcast_ref::<ServiceObject>() else {
        return own_component(value);
    };
    if is_uninitialized_lazy_object(value) {
        return Some(lazy_component(value, service));
    }
    let value = initialize_lazy_object(value).ok()?;
    ComponentObject::of(&value).or_else(|| own_component(&value))
}

/// The component of an object of an application's own class.
fn own_component(value: &Value) -> Option<Component> {
    ObjectComponent::of(value).map(|component| Arc::new(component) as Component)
}

/// The live lazy components, by the address of their proxy: the services
/// that take one proxy share its component, so the `set*()` calls one of
/// them receives reach the real service whichever uses it first. A
/// component holds its proxy, so a live entry's address is its proxy's.
static LAZY_COMPONENTS: Mutex<Vec<(usize, Weak<LazyComponent>)>> = Mutex::new(Vec::new());

/// The lazy component of the proxy `value` (`service`).
fn lazy_component(value: &Value, service: &ServiceObject) -> Component {
    let address = std::ptr::from_ref(service).addr();
    let mut components = LAZY_COMPONENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    components.retain(|(_, component)| component.strong_count() > 0);
    if let Some(component) = components
        .iter()
        .find(|(a, _)| *a == address)
        .and_then(|(_, component)| component.upgrade())
    {
        return component;
    }
    let component = Arc::new(LazyComponent {
        proxy: value.clone(),
        class: service.class().to_owned(),
        state: Mutex::new(State::default()),
    });
    components.push((address, Arc::downgrade(&component)));
    component
}

/// An aware interface's `set*()` call.
#[derive(Debug, Clone, Copy)]
enum Aware {
    Serializer,
    Normalizer,
    Denormalizer,
}

#[derive(Debug, Default)]
struct State {
    real: Option<Component>,
    calls: Vec<(Aware, Link)>,
}

/// A lazy proxy of a component service: see the module.
#[derive(Debug)]
pub struct LazyComponent {
    proxy: Value,
    class: String,
    state: Mutex<State>,
}

impl LazyComponent {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$proxy instanceof $interface` (an interface of the component).
    fn implements(&self, interface: &str) -> bool {
        self.proxy
            .as_object()
            .and_then(|object| object.downcast_ref::<ServiceObject>())
            .is_some_and(|service| service.instance_of(&format!("{NAMESPACE}{interface}")))
    }

    /// The real component, created now on the first call.
    fn real(&self) -> Result<Component> {
        let mut state = self.state();
        if let Some(real) = &state.real {
            return Ok(Arc::clone(real));
        }
        let value = initialize_lazy_object(&self.proxy)
            .map_err(|error| Error::runtime(error.to_string()))?;
        let real = component_of(&value).ok_or_else(|| {
            Error::logic(format!(
                "The lazy service of class \"{}\" is no serializer component.",
                self.class
            ))
        })?;
        for (aware, link) in state.calls.drain(..) {
            set(&real, aware, link);
        }
        state.real = Some(Arc::clone(&real));
        Ok(real)
    }

    /// A `set*()` call, kept until the real component exists.
    fn aware(&self, aware: Aware, link: Link) {
        let mut state = self.state();
        match &state.real {
            Some(real) => set(real, aware, link),
            None => state.calls.push((aware, link)),
        }
    }

    fn normalizer<T>(&self, f: impl FnOnce(&dyn NormalizerInterface) -> Result<T>) -> Result<T> {
        let real = self.real()?;
        f(real
            .as_normalizer()
            .ok_or_else(|| self.missing("NormalizerInterface"))?)
    }

    fn denormalizer<T>(
        &self,
        f: impl FnOnce(&dyn DenormalizerInterface) -> Result<T>,
    ) -> Result<T> {
        let real = self.real()?;
        f(real
            .as_denormalizer()
            .ok_or_else(|| self.missing("DenormalizerInterface"))?)
    }

    fn encoder(&self) -> Result<Component> {
        let real = self.real()?;
        if real.as_encoder().is_none() {
            return Err(self.missing("EncoderInterface"));
        }
        Ok(real)
    }

    fn decoder(&self) -> Result<Component> {
        let real = self.real()?;
        if real.as_decoder().is_none() {
            return Err(self.missing("DecoderInterface"));
        }
        Ok(real)
    }

    fn missing(&self, interface: &str) -> Error {
        Error::logic(format!(
            "The lazy service of class \"{}\" is no {interface}.",
            self.class
        ))
    }
}

fn set(component: &Component, aware: Aware, link: Link) {
    match aware {
        Aware::Serializer => {
            if let Some(c) = component.as_serializer_aware() {
                c.set_serializer(link);
            }
        }
        Aware::Normalizer => {
            if let Some(c) = component.as_normalizer_aware() {
                c.set_normalizer(link);
            }
        }
        Aware::Denormalizer => {
            if let Some(c) = component.as_denormalizer_aware() {
                c.set_denormalizer(link);
            }
        }
    }
}

impl SupportedTypesInterface for LazyComponent {
    /// The real component's; none when it cannot be created (the error
    /// comes with the next call).
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        let Ok(real) = self.real() else {
            return SupportedTypes::new();
        };
        if let Some(normalizer) = real.as_normalizer() {
            return normalizer.get_supported_types(format);
        }
        real.as_denormalizer()
            .map_or_else(SupportedTypes::new, |denormalizer| {
                denormalizer.get_supported_types(format)
            })
    }
}

impl NormalizerInterface for LazyComponent {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        self.normalizer(|n| n.normalize(data, format, context))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        self.normalizer(|n| n.supports_normalization(data, format, context))
    }
}

impl DenormalizerInterface for LazyComponent {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        self.denormalizer(|d| d.denormalize(data, ty, format, context))
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        self.denormalizer(|d| d.supports_denormalization(data, ty, format, context))
    }
}

/// The `supports*()` checks answer `false` when the real component cannot
/// be created (they cannot fail; the error comes with the next call).
impl EncoderInterface for LazyComponent {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let real = self.encoder()?;
        let Some(encoder) = real.as_encoder() else {
            return Err(self.missing("EncoderInterface"));
        };
        encoder.encode(data, format, context)
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.encoder().is_ok_and(|real| {
            real.as_encoder()
                .is_some_and(|encoder| encoder.supports_encoding(format, context))
        })
    }

    fn is_context_aware(&self) -> bool {
        self.implements("Encoder\\ContextAwareEncoderInterface")
    }

    fn is_normalization_aware(&self) -> bool {
        self.implements("Encoder\\NormalizationAwareInterface")
    }
}

impl DecoderInterface for LazyComponent {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        let real = self.decoder()?;
        let Some(decoder) = real.as_decoder() else {
            return Err(self.missing("DecoderInterface"));
        };
        decoder.decode(data, format, context)
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.decoder().is_ok_and(|real| {
            real.as_decoder()
                .is_some_and(|decoder| decoder.supports_decoding(format, context))
        })
    }

    fn is_context_aware(&self) -> bool {
        self.implements("Encoder\\ContextAwareDecoderInterface")
    }
}

impl SerializerAwareInterface for LazyComponent {
    fn set_serializer(&self, serializer: Link) {
        self.aware(Aware::Serializer, serializer);
    }
}

impl NormalizerAwareInterface for LazyComponent {
    fn set_normalizer(&self, normalizer: Link) {
        self.aware(Aware::Normalizer, normalizer);
    }
}

impl DenormalizerAwareInterface for LazyComponent {
    fn set_denormalizer(&self, denormalizer: Link) {
        self.aware(Aware::Denormalizer, denormalizer);
    }
}

impl SerializerComponent for LazyComponent {
    fn debug_type(&self) -> String {
        self.class.clone()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        self.implements("Normalizer\\NormalizerInterface")
            .then_some(self as &dyn NormalizerInterface)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        self.implements("Normalizer\\DenormalizerInterface")
            .then_some(self as &dyn DenormalizerInterface)
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        self.implements("Encoder\\EncoderInterface")
            .then_some(self as &dyn EncoderInterface)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        self.implements("Encoder\\DecoderInterface")
            .then_some(self as &dyn DecoderInterface)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        self.implements("SerializerAwareInterface")
            .then_some(self as &dyn SerializerAwareInterface)
    }

    fn as_normalizer_aware(&self) -> Option<&dyn NormalizerAwareInterface> {
        self.implements("Normalizer\\NormalizerAwareInterface")
            .then_some(self as &dyn NormalizerAwareInterface)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        self.implements("Normalizer\\DenormalizerAwareInterface")
            .then_some(self as &dyn DenormalizerAwareInterface)
    }

    fn default_context(&self) -> Option<PhpArray> {
        self.real().ok()?.default_context()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.proxy
            .as_object()
            .is_some_and(|object| object.instance_of(class))
    }
}
