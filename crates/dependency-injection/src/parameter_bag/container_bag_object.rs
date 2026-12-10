//! The `parameter_bag` service of a booted kernel: a `ContainerBag` over
//! the kernel's container, as a PHP object whose `get()` and `has()` read
//! the container's parameters. [`ContainerBag`](super::ContainerBag)
//! needs a dumped `Container`; a booted kernel's container is the
//! compiled `ContainerBuilder`, so this object reads it through
//! `ContainerInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::value::{PhpObject, Thrown};
use php_value::{Key, PhpArray, Value};

use crate::class_metadata::{ClassMetadata, ClassRegistry};
use crate::container_interface::ContainerInterface;
use crate::{Error, ErrorKind};

/// `Symfony\Component\DependencyInjection\ParameterBag\ContainerBag`.
pub const CLASS: &str = "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBag";

const INTERFACES: [&str; 4] = [
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBagInterface",
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\FrozenParameterBag",
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ParameterBagInterface",
    "Psr\\Container\\ContainerInterface",
];

/// `new ContainerBag($container)` over any container.
pub struct ContainerBagObject {
    container: Arc<dyn ContainerInterface>,
}

impl fmt::Debug for ContainerBagObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ContainerBagObject")
    }
}

impl ContainerBagObject {
    pub fn new(container: Arc<dyn ContainerInterface>) -> Arc<Self> {
        Arc::new(Self { container })
    }

    /// `$value instanceof ContainerBag`: the object.
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
        any.downcast::<Self>().ok()
    }

    /// `get($name)`.
    pub fn get(&self, name: &str) -> crate::Result<Value> {
        self.container.get_parameter(name)
    }

    /// `has($name)`.
    pub fn has(&self, name: &str) -> bool {
        self.container.has_parameter(name)
    }
}

impl psr_container::ContainerInterface for ContainerBagObject {
    fn get(&self, id: &[u8]) -> Result<Value, psr_container::Throwable> {
        Self::get(self, &String::from_utf8_lossy(id)).map_err(|e| Arc::new(e) as _)
    }

    fn has(&self, id: &[u8]) -> bool {
        Self::has(self, &String::from_utf8_lossy(id))
    }
}

fn name_argument(arguments: &[Value]) -> String {
    arguments
        .first()
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl PhpObject for ContainerBagObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || INTERFACES.iter().any(|i| class.eq_ignore_ascii_case(i))
    }

    fn methods(&self) -> Vec<String> {
        vec!["get".to_owned(), "has".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "get" => self
                .get(&name_argument(arguments))
                .map_err(|e| Thrown::new(e.class(), e.message(), e.code())),
            "has" => Ok(Value::Bool(self.has(&name_argument(arguments)))),
            _ => return None,
        })
    }
}

/// `new ContainerBag($container)` for a container's class registry: the
/// `parameter_bag` service over the `service_container` service. The
/// metadata the registry already has is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(
            || ClassMetadata::class(CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let container = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("container")))
                .cloned()
                .unwrap_or_default();
            let Some(container) = crate::container_builder::container_of(&container) else {
                return Err(Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($container) must be of type Symfony\\Component\\DependencyInjection\\Container, {} given",
                        container.debug_type()
                    ),
                ));
            };
            let container: Arc<dyn ContainerInterface> = container;
            Ok(Value::Object(ContainerBagObject::new(container)))
        });
    registry.add_class(class);
}
