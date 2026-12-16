//! The attribute classes of `Symfony\Component\DependencyInjection\Attribute`
//! that the compiler passes instantiate (`$attribute->newInstance()`).
//!
//! An attribute object is a PHP object of its class with its public
//! properties (`value` and `lazy` for `#[Autowire]` and its subclasses),
//! as its constructor builds it. Each class's constructor is a function
//! of its module, with its PHP parameters as the fields of an
//! `Arguments` struct (PHP's named arguments); [`new_instance`] reads
//! them from an attribute's recorded arguments. A class this crate does
//! not port is refused, since its constructor is PHP code.
//!
//! Upstream: none

pub mod autowire;
pub mod autowire_callable;
pub mod autowire_decorated;
pub mod autowire_inline;
pub mod autowire_iterator;
pub mod autowire_locator;
pub mod autowire_method_of;
pub mod autowire_service_closure;
pub mod lazy;
pub mod target;

use std::sync::Arc;

use php_value::array::Key;
use php_value::object::GenericObject;
use php_value::{PhpArray, Value};

use crate::class_metadata::{AttributeMetadata, ClassRegistry};
use crate::exception::{Error, Result};

/// `Autowire::class`.
pub const AUTOWIRE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire";
/// `AutowireCallable::class`.
pub const AUTOWIRE_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireCallable";
/// `AutowireDecorated::class`.
pub const AUTOWIRE_DECORATED: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireDecorated";
/// `AutowireInline::class`.
pub const AUTOWIRE_INLINE: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireInline";
/// `AutowireIterator::class`.
pub const AUTOWIRE_ITERATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireIterator";
/// `AutowireLocator::class`.
pub const AUTOWIRE_LOCATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireLocator";
/// `AutowireMethodOf::class`.
pub const AUTOWIRE_METHOD_OF: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireMethodOf";
/// `AutowireServiceClosure::class`.
pub const AUTOWIRE_SERVICE_CLOSURE: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireServiceClosure";
/// `Lazy::class`.
pub const LAZY: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Lazy";
/// `Target::class`.
pub const TARGET: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Target";

/// A class name as PHP compares it: no leading `\`, case-insensitive.
pub(crate) fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// The parent of a core attribute class.
fn core_parent(class: &str) -> Option<&'static str> {
    let k = key(class);
    [
        (AUTOWIRE_INLINE, AUTOWIRE),
        (AUTOWIRE_CALLABLE, AUTOWIRE_INLINE),
        (AUTOWIRE_METHOD_OF, AUTOWIRE_CALLABLE),
        (AUTOWIRE_ITERATOR, AUTOWIRE),
        (AUTOWIRE_LOCATOR, AUTOWIRE),
        (AUTOWIRE_SERVICE_CLOSURE, AUTOWIRE),
    ]
    .into_iter()
    .find(|(c, _)| key(c) == k)
    .map(|(_, p)| p)
}

/// `is_a($class, $parent, true)` for attribute classes: the core
/// hierarchy, then the class registry for user subclasses.
pub fn attribute_is_a(registry: &ClassRegistry, class: &str, parent: &str) -> bool {
    let mut current = Some(class.trim_start_matches('\\').to_string());
    let mut seen = 0;
    while let Some(c) = current {
        if key(&c) == key(parent) {
            return true;
        }
        seen += 1;
        if seen > 64 {
            return false;
        }
        current = core_parent(&c)
            .map(String::from)
            .or_else(|| registry.class(&c).and_then(|m| m.parent.clone()));
    }
    false
}

/// An object of `class` with these public properties.
pub(crate) fn object(class: &str, properties: PhpArray) -> Value {
    Value::Object(Arc::new(GenericObject::new(class, properties)))
}

/// The class of an object value.
pub(crate) fn object_class(value: &Value) -> Option<String> {
    value.as_object().map(|o| o.class().to_string())
}

/// `$object->$name` (`null` when absent).
pub fn property(value: &Value, name: &str) -> Value {
    value
        .as_object()
        .and_then(|o| o.properties().get(&Key::from(name)).cloned())
        .unwrap_or_default()
}

/// An argument of the attribute: by name, then by position (`None` when
/// absent).
pub(crate) fn arg(attribute: &AttributeMetadata, position: i64, name: &str) -> Option<Value> {
    attribute
        .arguments
        .get(&Key::from(name))
        .or_else(|| attribute.arguments.get(&Key::Int(position)))
        .cloned()
}

/// [`arg`], `null` counted as absent.
pub(crate) fn non_null_arg(
    attribute: &AttributeMetadata,
    position: i64,
    name: &str,
) -> Option<Value> {
    arg(attribute, position, name).filter(|v| !v.is_null())
}

/// A string argument (`null` counted as absent).
pub(crate) fn string_arg(
    attribute: &AttributeMetadata,
    position: i64,
    name: &str,
) -> Option<String> {
    non_null_arg(attribute, position, name).and_then(|v| string_of(&v))
}

/// The text of a string value.
pub(crate) fn string_of(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `$attribute->newInstance()` for the core attribute classes; any other
/// class is refused, since its constructor is PHP code.
pub fn new_instance(attribute: &AttributeMetadata) -> Result<Value> {
    core_new_instance(attribute).unwrap_or_else(|| Err(needs_php_code(attribute)))
}

/// `$attribute->newInstance()`: a core attribute class as
/// [`new_instance`], another one (such as a subclass of `Autowire`) by the
/// constructor the class registry gives it.
pub fn new_instance_in(registry: &ClassRegistry, attribute: &AttributeMetadata) -> Result<Value> {
    if let Some(instance) = core_new_instance(attribute) {
        return instance;
    }
    match registry
        .class(attribute.class.trim_start_matches('\\'))
        .and_then(|class| class.constructor.clone())
    {
        Some(constructor) => constructor.call(&attribute.arguments),
        None => Err(needs_php_code(attribute)),
    }
}

fn needs_php_code(attribute: &AttributeMetadata) -> Error {
    let class = attribute.class.trim_start_matches('\\');
    Error::logic(format!(
        "Instantiating the attribute \"{class}\" needs PHP code to run, which this build-time port does not do."
    ))
}

/// `newInstance()` of a core attribute class; `None` for another class.
fn core_new_instance(attribute: &AttributeMetadata) -> Option<Result<Value>> {
    let class = attribute.class.trim_start_matches('\\');
    let k = key(class);
    if k == key(AUTOWIRE) {
        return Some(autowire::new(
            AUTOWIRE,
            autowire::Arguments::from_attribute(attribute),
        ));
    }
    if k == key(AUTOWIRE_INLINE) {
        return Some(autowire_inline::new(
            &autowire_inline::Arguments::from_attribute(attribute),
        ));
    }
    if k == key(AUTOWIRE_CALLABLE) {
        return Some(autowire_callable::new(
            &autowire_callable::Arguments::from_attribute(attribute),
        ));
    }
    if k == key(AUTOWIRE_METHOD_OF) {
        return Some(autowire_method_of::new(
            &autowire_method_of::Arguments::from_attribute(attribute),
        ));
    }
    if k == key(AUTOWIRE_SERVICE_CLOSURE) {
        let service = string_arg(attribute, 0, "service").unwrap_or_default();
        return Some(Ok(autowire_service_closure::new(&service)));
    }
    if k == key(AUTOWIRE_ITERATOR) {
        return Some(Ok(autowire_iterator::new(attribute)));
    }
    if k == key(AUTOWIRE_LOCATOR) {
        return Some(autowire_locator::new(attribute));
    }
    if k == key(AUTOWIRE_DECORATED) {
        return Some(Ok(autowire_decorated::new()));
    }
    if k == key(LAZY) {
        return Some(Ok(lazy::new(
            arg(attribute, 0, "lazy").unwrap_or(Value::Bool(true)),
        )));
    }
    if k == key(TARGET) {
        return Some(Ok(target::new(string_arg(attribute, 0, "name").as_deref())));
    }
    None
}
