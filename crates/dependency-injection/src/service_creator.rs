//! Port of the object creation in ContainerBuilder.php's
//! `createService()`: instantiating a class, calling a factory or a
//! configurator, setting a property.
//!
//! PHP creates objects by class name (`new $class(...$arguments)`,
//! `$class::$method(...)`, `$function(...)`); here the class registry
//! holds the Rust [`Implementation`](crate::class_metadata::Implementation)
//! of each constructor, static method and function, and a
//! [`ServiceCreator`] calls it. A class that declares no `__construct()`
//! needs no implementation: its instance is a [`ServiceObject`] with the
//! class's public property defaults, as `newInstance()` makes it.
//!
//! The `ContainerBuilder` creates services with it, and so does the code
//! the emitter generates for a compiled container, so both create the
//! same objects.
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, Value};
pub use symfony_deprecation_contracts::trigger_deprecation;

use crate::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use crate::container_builder::object_creation_error;
use crate::exception::{Error, ErrorKind, Result};
use crate::service_object::{ServiceObject, call_method, method_exists};

/// What `$factory` is once resolved.
pub enum Factory {
    /// `[$serviceOrClass, $method]`.
    Method(Value, String),
    /// A function name (or `"Class::method"`).
    Function(String),
}

/// A PHP `Error` (the engine's, not the component's).
pub(crate) fn php_error(message: String) -> Error {
    Error::new(ErrorKind::Other("Error".to_owned()), message)
}

/// The text of a string value.
pub(crate) fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `str_contains($r->getDocComment() ?: '', "\n * @deprecated ")`.
pub fn is_deprecated_class(class: &ClassMetadata) -> bool {
    class
        .doc_comment
        .as_deref()
        .is_some_and(|doc| doc.contains("\n * @deprecated "))
}

/// `array_is_list($arguments)`, or the arguments with their keys stripped
/// of what precedes a `$` (`'$name'` named `name`).
pub fn spread(arguments: PhpArray) -> PhpArray {
    if arguments.is_list() {
        return arguments;
    }
    let mut out = PhpArray::new();
    for (key, value) in arguments.iter() {
        let key = match key {
            Key::Int(_) => key.clone(),
            Key::Str(name) => {
                let name = name.as_bytes();
                // preg_replace('/^.*\$/', '', $k)
                let name = name
                    .iter()
                    .rposition(|&b| b == b'$')
                    .map_or(name, |i| &name[i + 1..]);
                Key::from_bytes(name)
            }
        };
        out.insert(key, value.clone());
    }
    out
}

/// Creates objects through a class registry.
#[derive(Clone)]
pub struct ServiceCreator {
    classes: Arc<ClassRegistry>,
}

impl ServiceCreator {
    pub fn new(classes: Arc<ClassRegistry>) -> Self {
        Self { classes }
    }

    pub fn class_registry(&self) -> &Arc<ClassRegistry> {
        &self.classes
    }

    /// `$factory(...$arguments)` for service `$id`, with upstream's
    /// deprecation when a not deprecated service relies on a deprecated
    /// factory class.
    pub fn create_with_factory(
        &self,
        id: &str,
        factory: &Factory,
        arguments: &PhpArray,
        definition_is_deprecated: bool,
    ) -> Result<Value> {
        let service = self.call_factory(factory, arguments)?;
        if !definition_is_deprecated && let Factory::Method(Value::String(class), _) = factory {
            let class = self.reflect_for_creation(&class.to_string_lossy())?;
            if let Some(class) = class
                && is_deprecated_class(&class)
            {
                trigger_deprecation(
                    b"",
                    b"",
                    format!(
                        "The \"{id}\" service relies on the deprecated \"{}\" factory class. It should either be deprecated or its factory upgraded.",
                        class.name
                    )
                    .as_bytes(),
                );
            }
        }
        Ok(service)
    }

    /// `new $class(...$arguments)` for service `$id`, with upstream's
    /// deprecation when a not deprecated service relies on a deprecated
    /// class.
    pub fn create_instance(
        &self,
        id: &str,
        class: &str,
        arguments: &PhpArray,
        definition_is_deprecated: bool,
    ) -> Result<Value> {
        let reflected = self.reflect_for_creation(class)?;
        let service = instantiate(class, reflected.as_deref(), arguments)?;
        if !definition_is_deprecated
            && let Some(reflected) = reflected
            && is_deprecated_class(&reflected)
        {
            trigger_deprecation(
                b"",
                b"",
                format!(
                    "The \"{id}\" service relies on the deprecated \"{}\" class. It should either be deprecated or its implementation upgraded.",
                    reflected.name
                )
                .as_bytes(),
            );
        }
        Ok(service)
    }

    /// `new \ReflectionClass($class)` for creating an instance: the
    /// class, `None` for PHP's own `stdClass`, or the
    /// `ReflectionException`.
    pub fn reflect_for_creation(&self, class: &str) -> Result<Option<Arc<ClassMetadata>>> {
        let reflection_error = |message: String| {
            Error::new(ErrorKind::Other("ReflectionException".to_owned()), message)
        };
        match self.classes.reflect(class) {
            Ok(Some(found)) => Ok(Some(found)),
            Ok(None)
                if class
                    .trim_start_matches('\\')
                    .eq_ignore_ascii_case("stdClass") =>
            {
                Ok(None)
            }
            Ok(None) => Err(reflection_error(format!(
                "Class \"{}\" does not exist",
                class.trim_start_matches('\\')
            ))),
            Err(message) => Err(reflection_error(message)),
        }
    }

    /// `$factory(...$arguments)`.
    pub fn call_factory(&self, factory: &Factory, arguments: &PhpArray) -> Result<Value> {
        match factory {
            Factory::Method(target @ Value::Object(object), method) => {
                if !method_exists(target, method)
                    && self.static_method(object.class(), method).is_some()
                {
                    // `$object::staticMethod()` called on an instance
                    return self.call_static(object.class(), method, arguments);
                }
                let values: Vec<Value> = arguments.values().cloned().collect();
                call_method(target, method, &values)
            }
            Factory::Method(class, method) => self.call_static(&text(class), method, arguments),
            Factory::Function(name) => match name.split_once("::") {
                Some((class, method)) => self.call_static(class, method, arguments),
                None => self.call_function(name, arguments),
            },
        }
    }

    /// `$class::$method(...$arguments)`.
    pub fn call_static(&self, class: &str, method: &str, arguments: &PhpArray) -> Result<Value> {
        let class = class.trim_start_matches('\\');
        let Some(metadata) = self.classes.class(class) else {
            return Err(php_error(format!("Class \"{class}\" not found")));
        };
        let Some((_, found)) = self.classes.find_method(&metadata, method) else {
            return Err(php_error(format!(
                "Call to undefined method {}::{method}()",
                metadata.name
            )));
        };
        match &found.implementation {
            Some(implementation) => implementation.call(arguments),
            None => Err(object_creation_error(&format!(
                "Calling {}::{}()",
                metadata.name, found.name
            ))),
        }
    }

    /// `$function(...$arguments)`.
    pub fn call_function(&self, name: &str, arguments: &PhpArray) -> Result<Value> {
        let name = name.trim_start_matches('\\');
        let Some(function) = self.classes.function(name) else {
            return Err(php_error(format!("Call to undefined function {name}()")));
        };
        match &function.implementation {
            Some(implementation) => implementation.call(arguments),
            None => Err(object_creation_error(&format!(
                "Calling {}()",
                function.name
            ))),
        }
    }

    /// The public static method `$class::$method()`, if the class has it.
    pub fn static_method(&self, class: &str, method: &str) -> Option<MethodMetadata> {
        let metadata = self.classes.class(class.trim_start_matches('\\'))?;
        self.classes
            .find_method(&metadata, method)
            .map(|(_, m)| m)
            .filter(|m| m.is_static && m.is_public())
    }

    /// `is_callable($callable)`.
    pub fn is_callable(&self, callable: &Value) -> bool {
        let static_method = |class: &str, method: &str| self.static_method(class, method).is_some();
        match callable {
            Value::Array(callable) if callable.len() == 2 => {
                let (Some(target), Some(method)) =
                    (callable.get(&Key::Int(0)), callable.get(&Key::Int(1)))
                else {
                    return false;
                };
                let Value::String(method) = method else {
                    return false;
                };
                let method = method.to_string_lossy();
                match target {
                    Value::Object(object) => {
                        method_exists(target, &method) || static_method(object.class(), &method)
                    }
                    Value::String(class) => static_method(&class.to_string_lossy(), &method),
                    _ => false,
                }
            }
            Value::String(name) => {
                let name = name.to_string_lossy();
                match name.split_once("::") {
                    Some((class, method)) => static_method(class, method),
                    None => self
                        .classes
                        .function(name.trim_start_matches('\\'))
                        .is_some(),
                }
            }
            _ => false,
        }
    }

    /// `$callable(...$arguments)` of a callable `is_callable()` accepted.
    pub fn call_callable(&self, callable: &Value, arguments: &PhpArray) -> Result<Value> {
        let factory = match callable {
            Value::Array(callable) => Factory::Method(
                callable.get(&Key::Int(0)).cloned().unwrap_or_default(),
                callable.get(&Key::Int(1)).map_or_default(text),
            ),
            other => Factory::Function(text(other)),
        };
        self.call_factory(&factory, arguments)
    }
}

/// `$r->getConstructor() ? $r->newInstanceArgs($arguments) :
/// $r->newInstance()`.
pub fn instantiate(
    class: &str,
    reflected: Option<&ClassMetadata>,
    arguments: &PhpArray,
) -> Result<Value> {
    let Some(reflected) = reflected else {
        // stdClass
        return Ok(ServiceObject::new("stdClass").into_value());
    };
    if reflected.is_interface() {
        return Err(php_error(format!(
            "Cannot instantiate interface {}",
            reflected.name
        )));
    }
    if reflected.is_abstract {
        return Err(php_error(format!(
            "Cannot instantiate abstract class {}",
            reflected.name
        )));
    }
    if let Some(constructor) = &reflected.constructor {
        return constructor.call(arguments);
    }
    if reflected.declared_method("__construct").is_some() {
        return Err(object_creation_error(&format!(
            "Creating an instance of \"{class}\" (its constructor)"
        )));
    }
    let mut object = ServiceObject::new(reflected.name.clone());
    for interface in reflected.parent.iter().chain(&reflected.interfaces) {
        object = object.implements(interface.trim_start_matches('\\'));
    }
    for property in &reflected.properties {
        if property.is_static {
            continue;
        }
        if let Some(default) = &property.default {
            object.set_property(&property.name, default.clone());
        }
    }
    Ok(object.into_value())
}

/// `$service->$name = $value`.
pub fn set_property(service: &Value, name: &str, value: Value) -> Result<()> {
    match crate::object::downcast::<ServiceObject>(service) {
        Some(object) => {
            object.set_property(name, value);
            Ok(())
        }
        None => Err(php_error(format!(
            "Attempt to assign property \"{name}\" on {}",
            service.debug_type()
        ))),
    }
}
