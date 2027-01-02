//! Port of Symfony\Component\DependencyInjection\ServicesResetter.php and
//! ServicesResetterInterface.php.
//!
//! The resettable services are a [`RewindableGenerator`] of `id =>
//! service` (what the compiled container passes; an `\ArrayIterator` is
//! [`RewindableGenerator::from_pairs`]). `$resetMap` is a [`ResetMap`]:
//! PHP's `\WeakMap` of non-shared instances, holding weak references so
//! a dropped instance leaves it. Methods are called through
//! [`crate::service_object::call_method`].
//!
//! Upstream: symfony/dependency-injection ServicesResetter.php ServicesResetterInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};

use crate::argument::RewindableGenerator;
use crate::exception::{Error, Result};
use crate::service_object::{
    call_method, initialize_lazy_object, is_lazy_object, is_uninitialized_lazy_object,
    method_exists,
};

/// `Symfony\Component\DependencyInjection\ServicesResetter`.
pub const SERVICES_RESETTER_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\ServicesResetter";

/// `Symfony\Component\DependencyInjection\ServicesResetterInterface`.
pub const SERVICES_RESETTER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\ServicesResetterInterface";

/// `ServicesResetterInterface` (a `ShutdownInterface`): resets the
/// services tagged with "kernel.reset", between requests or messages and
/// on shutdown.
pub trait ServicesResetterInterface: Send + Sync {
    /// `reset()`.
    fn reset(&self) -> Result<()>;

    /// `reset(true)`: the services are being shut down.
    fn shutdown(&self) -> Result<()>;
}

/// The `on_shutdown` attribute of a "kernel.reset" tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnShutdown {
    /// `'flag'`: on shutdown, the method gets `true`.
    Flag,
    /// `'only'`: the method is called on shutdown only.
    Only,
}

impl OnShutdown {
    fn from_value(value: Option<&Value>) -> Option<Self> {
        match value?.to_php_string()?.as_bytes() {
            b"flag" => Some(Self::Flag),
            b"only" => Some(Self::Only),
            _ => None,
        }
    }
}

/// A reset method: `[$method, $optional, $onShutdown]`, or a string
/// (`"?method"` is optional).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetMethod {
    pub method: String,
    /// Whether a service without the method is ignored.
    pub optional: bool,
    pub on_shutdown: Option<OnShutdown>,
}

impl From<&str> for ResetMethod {
    fn from(method: &str) -> Self {
        let name = method.strip_prefix('?');
        Self {
            method: name.unwrap_or(method).to_owned(),
            optional: name.is_some(),
            on_shutdown: None,
        }
    }
}

impl ResetMethod {
    /// `[$method, $optional, $onShutdown]`.
    pub fn new(method: &str, optional: bool, on_shutdown: Option<OnShutdown>) -> Self {
        Self {
            method: method.to_owned(),
            optional,
            on_shutdown,
        }
    }

    /// A method as a container lists it: a string,
    /// `[$method, $optional, $onShutdown]` or `[$method => $onShutdown]`.
    pub fn from_value(value: &Value) -> Self {
        let string = |value: &Value| {
            value
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        let Value::Array(array) = value else {
            return Self::from(string(value).as_str());
        };
        let Some(method) = array.get(&Key::Int(0)).filter(|m| !m.is_null()) else {
            // a container compiled by an older 8.2-dev lists the methods as [$method => $onShutdown]
            return array.iter().next().map_or_else(
                || Self::from(""),
                |(key, on_shutdown)| Self {
                    on_shutdown: OnShutdown::from_value(Some(on_shutdown)),
                    ..Self::from(String::from_utf8_lossy(&key.bytes()).as_ref())
                },
            );
        };
        Self {
            method: string(method),
            optional: array.get(&Key::Int(1)).is_some_and(Value::is_truthy),
            on_shutdown: OnShutdown::from_value(array.get(&Key::Int(2))),
        }
    }
}

type Entries = Vec<(Weak<dyn PhpObject>, Vec<ResetMethod>)>;

/// A `\WeakMap` of objects to their reset methods.
#[derive(Clone, Default)]
pub struct ResetMap(Arc<Mutex<Entries>>);

impl fmt::Debug for ResetMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WeakMap({})", self.count())
    }
}

impl ResetMap {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Entries> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$map[$object] = $methods`.
    pub fn insert(&self, object: &Object, methods: Vec<ResetMethod>) {
        let weak = Arc::downgrade(object);
        let mut entries = self.lock();
        entries.retain(|(w, _)| w.strong_count() > 0);
        match entries.iter_mut().find(|(w, _)| Weak::ptr_eq(w, &weak)) {
            Some(entry) => entry.1 = methods,
            None => entries.push((weak, methods)),
        }
    }

    /// `count($map)`: the live objects.
    pub fn count(&self) -> usize {
        self.lock()
            .iter()
            .filter(|(w, _)| w.strong_count() > 0)
            .count()
    }

    /// The live objects with their methods.
    pub fn entries(&self) -> Vec<(Object, Vec<ResetMethod>)> {
        self.lock()
            .iter()
            .filter_map(|(w, m)| w.upgrade().map(|o| (o, m.clone())))
            .collect()
    }

    /// Whether both handles are the same map (`===`).
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The map as a `\WeakMap` object value.
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The map a `\WeakMap` object value holds.
    pub fn from_value(value: &Value) -> Option<Self> {
        crate::object::downcast::<Self>(value).cloned()
    }
}

impl PhpObject for ResetMap {
    fn class(&self) -> &'static str {
        "WeakMap"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `ServicesResetter`.
pub struct ServicesResetter(Mutex<Option<Resettable>>);

/// What a [`ServicesResetter`] resets, until it is shut down.
struct Resettable {
    services: Arc<RewindableGenerator>,
    methods: Vec<(String, Vec<ResetMethod>)>,
    map: Option<ResetMap>,
}

impl fmt::Debug for ServicesResetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServicesResetter#{:p}", std::ptr::from_ref(self))
    }
}

impl PhpObject for ServicesResetter {
    fn class(&self) -> &str {
        SERVICES_RESETTER_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    /// `$resetter->reset($shutdown)`.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        if !name.eq_ignore_ascii_case("reset") {
            return None;
        }
        Some(
            self.do_reset(arguments.first().is_some_and(Value::is_truthy))
                .map(|()| Value::Null)
                .map_err(|e| {
                    php2rs_compatibility_tools::value::value::Thrown::new(
                        e.class(),
                        e.message(),
                        e.code(),
                    )
                }),
        )
    }
}

/// A PHP array key as `$id`.
fn key_string(key: &Value) -> String {
    match key {
        Value::Int(i) => i.to_string(),
        Value::String(s) => s.to_string_lossy().into_owned(),
        other => other.debug_type(),
    }
}

impl ServicesResetter {
    /// `new ServicesResetter($resettableServices, $resetMethods,
    /// $resetMap)`: `reset_methods` is id => methods (a string is a
    /// one-method list, as `(array)` makes it).
    pub fn new(
        resettable_services: RewindableGenerator,
        reset_methods: Vec<(String, Vec<ResetMethod>)>,
        reset_map: Option<ResetMap>,
    ) -> Self {
        Self(Mutex::new(Some(Resettable {
            services: Arc::new(resettable_services),
            methods: reset_methods,
            map: reset_map,
        })))
    }

    /// The resetter as an object value.
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// `reset()`: every reset method runs; the first error is returned
    /// after all ran.
    pub fn reset(&self) -> Result<()> {
        self.do_reset(false)
    }

    /// `reset(true)`: the services are being shut down; the resetter then
    /// forgets them.
    pub fn shutdown(&self) -> Result<()> {
        self.do_reset(true)
    }

    /// The keys of `$resetMethods`: the ids of the services that are reset,
    /// in order; none after `reset(true)`.
    pub fn reset_ids(&self) -> Vec<String> {
        self.lock().as_ref().map_or_default(|resettable| {
            resettable
                .methods
                .iter()
                .map(|(id, _)| id.clone())
                .collect()
        })
    }

    fn lock(&self) -> MutexGuard<'_, Option<Resettable>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn do_reset(&self, shutdown: bool) -> Result<()> {
        let result = self.reset_all(shutdown);
        if shutdown {
            let resettable = self.lock().take();
            // dropped unlocked: the destructors may call the resetter
            drop(resettable);
        }
        result
    }

    fn reset_all(&self, shutdown: bool) -> Result<()> {
        let (services, methods, map) = match &*self.lock() {
            Some(resettable) => (
                Arc::clone(&resettable.services),
                resettable.methods.clone(),
                resettable.map.clone(),
            ),
            None => return Ok(()),
        };

        let mut throwable: Option<Error> = None;
        for item in services.get_iterator() {
            let (id, service) = item?;
            let id = key_string(&id);
            if let Some((_, methods)) = methods.iter().find(|(i, _)| *i == id) {
                reset_instance(&service, methods, &mut throwable, shutdown);
            }
        }

        if let Some(map) = &map {
            for (service, methods) in map.entries() {
                reset_instance(&Value::Object(service), &methods, &mut throwable, shutdown);
            }
        }

        match throwable {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

impl ServicesResetterInterface for ServicesResetter {
    fn reset(&self) -> Result<()> {
        Self::reset(self)
    }

    fn shutdown(&self) -> Result<()> {
        Self::shutdown(self)
    }
}

/// `resetInstance($service, $methods, $throwable, $shutdown)`.
fn reset_instance(
    service: &Value,
    methods: &[ResetMethod],
    throwable: &mut Option<Error>,
    shutdown: bool,
) {
    if is_uninitialized_lazy_object(service) {
        return;
    }

    let mut service = service.clone();
    for ResetMethod {
        method,
        optional,
        on_shutdown,
    } in methods
    {
        if !shutdown && *on_shutdown == Some(OnShutdown::Only) {
            continue;
        }
        if is_lazy_object(&service) && !method_exists(&service, method) {
            // proxies of interfaces only have the methods of these interfaces
            match initialize_lazy_object(&service) {
                Ok(real) => service = real,
                Err(e) => {
                    throwable.get_or_insert(e);
                    return;
                }
            }
        }

        if *optional && !method_exists(&service, method) {
            continue;
        }
        let arguments: &[Value] = if shutdown && *on_shutdown == Some(OnShutdown::Flag) {
            &[Value::Bool(true)]
        } else {
            &[]
        };
        if let Err(e) = call_method(&service, method, arguments) {
            // failing to reset one service should not prevent resetting
            // the remaining ones
            throwable.get_or_insert(e);
        }
    }
}

/// The constructor of `ServicesResetter` for a container's class
/// registry: `new ServicesResetter($resettableServices, $resetMethods,
/// $resetMap)`, the services an iterator (the container's
/// `RewindableGenerator`), the methods `id => string|list`, the
/// `$resetMap` a [`ResetMap`] value (another object is a new map). The
/// metadata the registry already has is kept.
pub fn register_classes(registry: &mut crate::class_metadata::ClassRegistry) {
    if registry.class(SERVICES_RESETTER_INTERFACE).is_none() {
        registry.add_class(crate::class_metadata::ClassMetadata::interface(
            SERVICES_RESETTER_INTERFACE,
        ));
    }
    let class = registry.class(SERVICES_RESETTER_CLASS).map_or_else(
        || {
            crate::class_metadata::ClassMetadata::class(SERVICES_RESETTER_CLASS)
                .with_interfaces(&[SERVICES_RESETTER_INTERFACE])
        },
        |c| (*c).clone(),
    );
    registry.add_class(class.with_constructor(|arguments| {
        let argument = |position: i64, name: &str| {
            arguments
                .get(&php2rs_compatibility_tools::value::Key::Int(position))
                .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::from(name)))
                .cloned()
                .unwrap_or_default()
        };
        let services = argument(0, "resettableServices");
        if crate::object::downcast::<RewindableGenerator>(&services).is_none() {
            return Err(Error::new(
                crate::exception::ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{SERVICES_RESETTER_CLASS}::__construct(): Argument #1 ($resettableServices) must be of type Traversable, {} given",
                    services.debug_type()
                ),
            ));
        }
        let counted = services.clone();
        let generator = RewindableGenerator::with_count_callback(
            move || match crate::object::downcast::<RewindableGenerator>(&services) {
                Some(generator) => generator.get_iterator(),
                None => Box::new(std::iter::empty()),
            },
            move || {
                crate::object::downcast::<RewindableGenerator>(&counted)
                    .map_or(Ok(0), RewindableGenerator::count)
            },
        );
        let mut methods = Vec::new();
        if let Some(array) = argument(1, "resetMethods").as_array() {
            for (id, value) in array.iter() {
                let id = String::from_utf8_lossy(&id.bytes()).into_owned();
                let list = match value {
                    Value::Array(list) => list.values().map(ResetMethod::from_value).collect(),
                    method => vec![ResetMethod::from_value(method)],
                };
                methods.push((id, list));
            }
        }
        let reset_map = match argument(2, "resetMap") {
            Value::Null => None,
            map => Some(ResetMap::from_value(&map).unwrap_or_default()),
        };
        Ok(ServicesResetter::new(generator, methods, reset_map).into_value())
    }));
}
