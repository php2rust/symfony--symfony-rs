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

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::resolver::Resolver;
use super::{escape_value, unescape_value};
use crate::class_metadata::{ClassMetadata, ClassRegistry};
use crate::container_interface::ContainerInterface;
use crate::{Error, ErrorKind};

/// `Symfony\Component\DependencyInjection\ParameterBag\ContainerBag`.
pub const CLASS: &str = "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBag";

const INTERFACES: [&str; 5] = [
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBagInterface",
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\FrozenParameterBag",
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ParameterBag",
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ParameterBagInterface",
    "Psr\\Container\\ContainerInterface",
];

const METHODS: [&str; 16] = [
    "all",
    "get",
    "has",
    "allDeprecated",
    "allNonEmpty",
    "isResolved",
    "resolveValue",
    "resolveString",
    "escapeValue",
    "unescapeValue",
    // These are refused: the bag is frozen.
    "add",
    "cannotBeEmpty",
    "clear",
    "deprecate",
    "remove",
    "set",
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

    /// `all()`.
    pub fn all(&self) -> crate::Result<PhpArray> {
        self.container.all_parameters()
    }

    /// `resolveValue($value)`.
    pub fn resolve_value(&self, value: &Value) -> crate::Result<Value> {
        let get = |name: &[u8]| self.get(&String::from_utf8_lossy(name));
        let resolver = Resolver {
            get: &get,
            is_resolved: false,
        };
        resolver.resolve_value(value, &[])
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
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS
            .into_iter()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        let first = arguments.first().unwrap_or(&Value::Null);
        let result = match method {
            "all" => self.all().map(Value::Array),
            "get" => self.get(&name_argument(arguments)),
            "has" => Ok(self.has(&name_argument(arguments)).into()),
            "allDeprecated" | "allNonEmpty" => Ok(PhpArray::new().into()),
            "isResolved" => Ok(false.into()),
            "resolveValue" | "resolveString" => self.resolve_value(first),
            "escapeValue" => Ok(escape_value(first)),
            "unescapeValue" => Ok(unescape_value(first)),
            _ => Err(Error::new(
                ErrorKind::Logic,
                format!("Impossible to call {method}() on a frozen ParameterBag."),
            )),
        };
        Some(result.map_err(|e| Thrown::new(e.class(), e.message(), e.code())))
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
            let Some(container) = crate::container_builder::container_handle_of(&container) else {
                return Err(Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($container) must be of type Symfony\\Component\\DependencyInjection\\Container, {} given",
                        container.debug_type()
                    ),
                ));
            };
            Ok(Value::Object(ContainerBagObject::new(container)))
        });
    registry.add_class(class);
}
