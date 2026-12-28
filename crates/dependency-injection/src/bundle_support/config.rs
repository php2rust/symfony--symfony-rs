//! The PHP operations that bundles use on their processed
//! configuration and on the classes the application has: `$config['key']`,
//! `isset()`, `class_exists()`, `interface_exists()`, a class's file,
//! and the exceptions PHP's own classes stand for.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::definition::DefinitionConfigurator;

use crate::class_metadata::{AttributeMetadata, ClassKind, ClassRegistry};
use crate::{Error, ErrorKind};

/// `null`, for a missing key.
static NULL: Value = Value::Null;

/// `$array[$key]` (`null` when it is missing or `$array` is not an
/// array).
pub fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value
        .as_array()
        .and_then(|a| a.get(&Key::from(key)))
        .unwrap_or(&NULL)
}

/// `$array[$key]` of an array.
pub fn get<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap_or(&NULL)
}

/// `$array[$key]` as an array (empty when it is not one).
pub fn array(array: &PhpArray, key: &str) -> PhpArray {
    get(array, key).as_array().cloned().unwrap_or_default()
}

/// `isset($array[$key])`.
pub fn isset(array: &PhpArray, key: &str) -> bool {
    !get(array, key).is_null()
}

/// `(bool) $array[$key]`.
pub fn truthy(array: &PhpArray, key: &str) -> bool {
    get(array, key).is_truthy()
}

/// `(string) $value`.
pub fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `$array[$key]` as a string, `None` when it is `null` or missing.
pub fn opt_string(array: &PhpArray, key: &str) -> Option<String> {
    let value = get(array, key);
    (!value.is_null()).then(|| string(value))
}

/// `['a', 'b', ...]`.
pub fn strings<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> PhpArray {
    PhpArray::list(items.into_iter().map(|s| Value::from(s.as_ref())))
}

/// `array_merge($a, $b)`: string keys of `$b` replace, int keys are
/// renumbered after `$a`'s.
pub fn merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// `array_values(array_unique($array))` of strings.
pub fn unique_values(array: &PhpArray) -> PhpArray {
    let mut seen: Vec<String> = Vec::new();
    let mut out = PhpArray::new();
    for value in array.values() {
        let text = string(value);
        if !seen.contains(&text) {
            seen.push(text);
            let _ = out.push(value.clone());
        }
    }
    out
}

/// An array key as PHP's string interpolation writes it.
pub fn key(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// PHP's `\LogicException`.
pub fn php_logic(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Other("LogicException".to_owned()), message)
}

/// PHP's `\UnexpectedValueException`.
pub fn php_unexpected_value(message: impl Into<String>) -> Error {
    Error::new(
        ErrorKind::Other("UnexpectedValueException".to_owned()),
        message,
    )
}

/// What PHP's class lookups answer, from the class registry.
#[derive(Debug, Clone)]
pub struct Classes(pub Arc<ClassRegistry>);

impl Classes {
    /// The classes of the container that a configuration tree is made for
    /// (`None` for a tree without a container).
    pub fn of(definition: &DefinitionConfigurator) -> Option<Self> {
        definition
            .classes()?
            .downcast::<ClassRegistry>()
            .ok()
            .map(Self)
    }

    /// `class_exists($class)`.
    pub fn class_exists(&self, class: &str) -> bool {
        self.0
            .class(class)
            .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
    }

    /// `interface_exists($class)`.
    pub fn interface_exists(&self, class: &str) -> bool {
        self.0.class(class).is_some_and(|c| c.is_interface())
    }

    /// `ContainerBuilder::willBeAvailable($package, $class, $parents)`:
    /// whether the registry has the class and Composer's data makes its
    /// package available (see
    /// [`crate::container_builder::will_be_available`]).
    pub fn will_be_available(&self, package: &str, class: &str, parents: &[&str]) -> bool {
        crate::container_builder::will_be_available(&self.0, package, class, parents)
    }

    /// `method_exists($class, $method)`.
    pub fn method_exists(&self, class: &str, method: &str) -> bool {
        self.0
            .class(class)
            .is_some_and(|c| self.0.find_method(&c, method).is_some())
    }

    /// `$class::NAME`, when the class and its constant are known
    /// (`\defined($class.'::NAME')`).
    pub fn constant(&self, class: &str, name: &str) -> Option<Value> {
        let class = self.0.class(class)?;
        self.0
            .constants(&class)
            .into_iter()
            .find_map(|(n, value)| (n == name).then_some(value))
    }

    /// `property_exists($class, $property)`: the class or one of its
    /// parents declares it.
    pub fn property_exists(&self, class: &str, property: &str) -> bool {
        let mut next = self.0.class(class);
        while let Some(current) = next {
            if current.properties.iter().any(|p| p.name == property) {
                return true;
            }
            next = current
                .parent
                .as_deref()
                .and_then(|parent| self.0.class(parent));
        }
        false
    }

    /// `dirname((new \ReflectionClass($class))->getFileName(), $levels)`.
    pub fn dirname(&self, class: &str, levels: usize) -> Option<String> {
        let mut dir = self.0.class(class)?.file.clone()?;
        for _ in 0..levels {
            dir = php2rs_compatibility_tools::value::path::dirname_str(&dir);
        }
        Some(dir)
    }

    /// `get_object_vars($attribute)` of the attribute's instance, made by
    /// its class's constructor in the registry.
    pub fn attribute_vars(&self, attribute: &AttributeMetadata) -> Result<PhpArray, Error> {
        let class = attribute.class.trim_start_matches('\\');
        let constructor = self.0.class(class).and_then(|c| c.constructor.clone());
        let Some(constructor) = constructor else {
            return Err(Error::logic(format!(
                "Instantiating the attribute \"{class}\" needs PHP code to run, which this build-time port does not do; the class metadata must give its constructor."
            )));
        };
        match constructor.call(&attribute.arguments)? {
            Value::Object(object) => Ok(object.properties()),
            _ => Err(Error::logic(format!(
                "The constructor of \"{class}\" does not give an object."
            ))),
        }
    }
}
