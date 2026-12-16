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

use php_value::value::PhpObject;
use php_value::{Object, PhpArray, Value};

use crate::argument::RewindableGenerator;
use crate::exception::{Error, Result};
use crate::service_object::{call_method, is_uninitialized_lazy_object, method_exists};

/// `Symfony\Component\DependencyInjection\ServicesResetter`.
pub const SERVICES_RESETTER_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\ServicesResetter";

/// `Symfony\Component\DependencyInjection\ServicesResetterInterface`.
pub const SERVICES_RESETTER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\ServicesResetterInterface";

/// `ServicesResetterInterface` (a `ResetInterface`).
pub trait ServicesResetterInterface: Send + Sync {
    /// `reset()`.
    fn reset(&self) -> Result<()>;
}

type Entries = Vec<(Weak<dyn PhpObject>, Vec<String>)>;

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
    pub fn insert(&self, object: &Object, methods: Vec<String>) {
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
    pub fn entries(&self) -> Vec<(Object, Vec<String>)> {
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
pub struct ServicesResetter {
    resettable_services: RewindableGenerator,
    reset_methods: Vec<(String, Vec<String>)>,
    reset_map: Option<ResetMap>,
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

    /// `$resetter->reset()`.
    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, php_value::value::Thrown>> {
        if !name.eq_ignore_ascii_case("reset") {
            return None;
        }
        Some(
            self.reset()
                .map(|()| Value::Null)
                .map_err(|e| php_value::value::Thrown::new(e.class(), e.message(), e.code())),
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
        reset_methods: Vec<(String, Vec<String>)>,
        reset_map: Option<ResetMap>,
    ) -> Self {
        Self {
            resettable_services,
            reset_methods,
            reset_map,
        }
    }

    /// The resetter as an object value.
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// `reset()`: every reset method runs; the first error is returned
    /// after all ran.
    pub fn reset(&self) -> Result<()> {
        let mut throwable: Option<Error> = None;
        for item in self.resettable_services.get_iterator() {
            let (id, service) = item?;
            let id = key_string(&id);
            let methods = self
                .reset_methods
                .iter()
                .find(|(i, _)| *i == id)
                .map_or_default(|(_, m)| m.clone());
            reset_instance(&service, &methods, &mut throwable);
        }

        if let Some(reset_map) = &self.reset_map {
            for (service, methods) in reset_map.entries() {
                reset_instance(&Value::Object(service), &methods, &mut throwable);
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
}

fn reset_instance(service: &Value, methods: &[String], throwable: &mut Option<Error>) {
    if is_uninitialized_lazy_object(service) {
        return;
    }

    for reset_method in methods {
        let mut method = reset_method.as_str();
        if let Some(optional) = method.strip_prefix('?') {
            method = optional;
            if !method_exists(service, method) {
                continue;
            }
        }
        if let Err(e) = call_method(service, method, &[]) {
            // failing to reset one service should not prevent resetting
            // the remaining ones
            throwable.get_or_insert(e);
        }
    }
}

/// The constructor of `ServicesResetter` for a container's class
/// registry: `new ServicesResetter($resettableServices, $resetMethods,
/// $resetMap)`, the services an iterator (the container's
/// `RewindableGenerator`), the methods `id => string|string[]`, the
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
                .get(&php_value::Key::Int(position))
                .or_else(|| arguments.get(&php_value::Key::from(name)))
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
                    Value::Array(list) => list
                        .iter()
                        .map(|(_, m)| m.to_php_string().unwrap_or_default())
                        .collect(),
                    other => vec![other.to_php_string().unwrap_or_default()],
                };
                let list = list
                    .iter()
                    .map(|m| String::from_utf8_lossy(m.as_bytes()).into_owned())
                    .collect();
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
