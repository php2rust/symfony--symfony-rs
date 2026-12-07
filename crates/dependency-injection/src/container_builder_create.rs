//! Port of ContainerBuilder.php's `createService()`, `callMethod()` and
//! `shareService()`: creating a service from its definition.
//!
//! PHP creates objects by class name (`new $class(...$arguments)`,
//! `$class::$method(...)`, `$function(...)`); here the class registry
//! holds the Rust [`Implementation`](crate::class_metadata::Implementation)
//! of each constructor, static method and function, and the builder calls
//! it. A class that declares no `__construct()` needs no implementation:
//! its instance is a [`ServiceObject`] with the class's public property
//! defaults, as `newInstance()` makes it. Methods are called on the
//! service objects ([`call_method`]), by name, with positional
//! arguments: a method call's named arguments are passed in their order.
//!
//! Not created here (an error says so): lazy services (proxies),
//! `Closure::fromCallable()` services, expression factories (`@=`), and a
//! service tagged `container.tracked_for_reset`. `setFile()`'s file is not
//! loaded: there is no PHP to load.
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use super::{ContainerBuilder, InlineServices, object_creation_error};
use crate::class_metadata::{ClassMetadata, MethodMetadata};
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::{Error, ErrorKind, Result};
use crate::reference::Reference;
use crate::service_object::{ServiceObject, call_method, method_exists};

/// What `$factory` is once resolved.
enum Factory {
    /// `[$serviceOrClass, $method]`.
    Method(Value, String),
    /// A function name (or `"Class::method"`).
    Function(String),
}

/// A PHP `Error` (the engine's, not the component's).
fn php_error(message: String) -> Error {
    Error::new(ErrorKind::Other("Error".to_owned()), message)
}

/// The text of a string value.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `str_contains($r->getDocComment() ?: '', "\n * @deprecated ")`.
fn is_deprecated_class(class: &ClassMetadata) -> bool {
    class
        .doc_comment
        .as_deref()
        .is_some_and(|doc| doc.contains("\n * @deprecated "))
}

/// `array_is_list($arguments)`, or the arguments with their keys stripped
/// of what precedes a `$` (`'$name'` named `name`).
fn spread(arguments: PhpArray) -> PhpArray {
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

impl ContainerBuilder {
    /// `createService($definition, $inlineServices, $isConstructorArgument, $id)`.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    pub(super) fn create_service(
        &mut self,
        definition: &Definition,
        inline_services: &mut InlineServices,
        is_constructor_argument: bool,
        id: Option<&str>,
    ) -> Result<Value> {
        // `"\0".spl_object_id($definition)`
        let inline_key = match definition.to_value() {
            Value::Object(object) => format!("\0{:p}", Arc::as_ptr(&object).cast::<()>()),
            _ => String::from("\0"),
        };
        if id.is_none()
            && let Some(service) = inline_services.get(&inline_key)
        {
            return Ok(service.clone());
        }
        let shown = id.unwrap_or("");
        if definition.is_child() {
            return Err(Error::runtime(format!(
                "Constructing service \"{shown}\" from a parent definition is not supported at build time."
            )));
        }
        if definition.is_synthetic() {
            return Err(Error::runtime(format!(
                "You have requested a synthetic service (\"{shown}\"). The DIC does not know how to construct this service."
            )));
        }
        if let Some(deprecation) = definition.deprecation(shown) {
            trigger_deprecation(
                deprecation.package.as_bytes(),
                deprecation.version.as_bytes(),
                deprecation.message.as_bytes(),
            );
        }

        let class = self
            .parameter_bag
            .resolve_value(&definition.class().map_or(Value::Null, Value::from), &[])?;
        let factory = definition.factory();
        if let Value::Array(callable) = &factory
            && callable.get(&Key::Int(0)).map(text).as_deref() == Some("Closure")
            && callable.get(&Key::Int(1)).map(text).as_deref() == Some("fromCallable")
        {
            return Err(object_creation_error(&format!(
                "Creating the closure service \"{shown}\" (Closure::fromCallable())"
            )));
        }
        if definition.is_lazy() {
            return Err(object_creation_error(&format!(
                "Creating the lazy service \"{shown}\" (a proxy)"
            )));
        }

        let factory = match &factory {
            Value::Null => None,
            Value::Array(callable) => {
                let target = self.parameter_bag.resolve_value(
                    &callable.get(&Key::Int(0)).cloned().unwrap_or_default(),
                    &[],
                )?;
                let target =
                    self.do_resolve_services(&target, inline_services, is_constructor_argument)?;
                let method = callable.get(&Key::Int(1)).map_or_default(text);
                Some(Factory::Method(target, method))
            }
            Value::String(name) if name.as_bytes().starts_with(b"@=") => {
                return Err(object_creation_error(&format!(
                    "The expression factory of service \"{shown}\""
                )));
            }
            Value::String(name) => Some(Factory::Function(name.to_string_lossy().into_owned())),
            _ => {
                return Err(Error::runtime(format!(
                    "Cannot create service \"{shown}\" because of invalid factory."
                )));
            }
        };

        let arguments = self
            .parameter_bag
            .resolve_value(&Value::Array(definition.arguments()), &[])?;
        let arguments = self.parameter_bag.unescape_value(&arguments);
        let arguments =
            self.do_resolve_services(&arguments, inline_services, is_constructor_argument)?;

        if let Some(id) = id
            && definition.is_shared()
            && let Some(service) = self.services.get(id).or_else(|| self.privates.get(id))
        {
            return Ok(service.clone());
        }

        let arguments = spread(match arguments {
            Value::Array(arguments) => arguments,
            _ => PhpArray::new(),
        });

        let service = if let Some(factory) = &factory {
            let service = self.call_factory(factory, &arguments)?;
            if !definition.is_deprecated()
                && let Factory::Method(Value::String(class), _) = factory
            {
                let class = self.reflect_for_creation(&class.to_string_lossy())?;
                if let Some(class) = class
                    && is_deprecated_class(&class)
                {
                    trigger_deprecation(
                        b"",
                        b"",
                        format!(
                            "The \"{shown}\" service relies on the deprecated \"{}\" factory class. It should either be deprecated or its factory upgraded.",
                            class.name
                        )
                        .as_bytes(),
                    );
                }
            }
            service
        } else {
            let class = text(&class);
            let reflected = self.reflect_for_creation(&class)?;
            let service = instantiate(&class, reflected.as_deref(), &arguments)?;
            if !definition.is_deprecated()
                && let Some(reflected) = reflected
                && is_deprecated_class(&reflected)
            {
                trigger_deprecation(
                    b"",
                    b"",
                    format!(
                        "The \"{shown}\" service relies on the deprecated \"{}\" class. It should either be deprecated or its implementation upgraded.",
                        reflected.name
                    )
                    .as_bytes(),
                );
            }
            service
        };

        match self.set_up_service(definition, service, id, &inline_key, inline_services) {
            Ok(service) => Ok(service),
            Err(e) => {
                // evict the partially-configured instance
                inline_services.remove(id.unwrap_or(&inline_key));
                if let Some(id) = id {
                    self.services.remove(id);
                    self.privates.remove(id);
                }
                Err(e)
            }
        }
    }

    /// What follows the instantiation in `createService()`: sharing,
    /// properties, method calls (and withers) and the configurator.
    fn set_up_service(
        &mut self,
        definition: &Definition,
        mut service: Value,
        id: Option<&str>,
        inline_key: &str,
        inline_services: &mut InlineServices,
    ) -> Result<Value> {
        let calls = definition.method_calls();
        let last_wither = calls
            .iter()
            .filter(|(_, call)| match call {
                Value::Array(call) => call.get(&Key::Int(2)).is_some_and(Value::is_truthy),
                _ => false,
            })
            .map(|(k, _)| k.clone())
            .last();

        if last_wither.is_none() {
            // share only if no withers are found
            self.share_service(definition, &service, id, inline_key, inline_services);
        }

        let properties = self
            .parameter_bag
            .resolve_value(&Value::Array(definition.properties()), &[])?;
        let properties = self.parameter_bag.unescape_value(&properties);
        if let Value::Array(properties) =
            self.do_resolve_services(&properties, inline_services, false)?
        {
            for (name, value) in properties.iter() {
                set_property(
                    &service,
                    &String::from_utf8_lossy(&name.bytes()),
                    value.clone(),
                )?;
            }
        }

        for (k, call) in calls.iter() {
            service = self.call_service_method(service, call, inline_services)?;
            if last_wither.as_ref() == Some(k) {
                // share only if this is the last wither
                self.share_service(definition, &service, id, inline_key, inline_services);
            }
        }

        let configurator = definition.configurator();
        if configurator.is_truthy() {
            let callable = match configurator {
                Value::Array(callable) => {
                    let mut callable = callable;
                    let first = self.parameter_bag.resolve_value(
                        &callable.get(&Key::Int(0)).cloned().unwrap_or_default(),
                        &[],
                    )?;
                    let first = if let Some(reference) = Reference::from_value(&first) {
                        self.do_get(
                            reference.id(),
                            reference.invalid_behavior(),
                            Some(inline_services),
                            false,
                        )?
                        .unwrap_or_default()
                    } else if let Some(definition) = Definition::from_value(&first) {
                        self.create_service(&definition, inline_services, false, None)?
                    } else {
                        first
                    };
                    callable.insert(Key::Int(0), first);
                    Value::Array(callable)
                }
                other => other,
            };
            if !self.is_callable(&callable) {
                return Err(Error::invalid_argument(format!(
                    "The configure callable for class \"{}\" is not a callable.",
                    service.debug_type()
                )));
            }
            self.call_callable(&callable, &PhpArray::list([service.clone()]))?;
        }

        if definition.has_tag("container.tracked_for_reset") {
            return Err(object_creation_error(
                "Tracking a service for reset (\"container.tracked_for_reset\")",
            ));
        }

        Ok(service)
    }

    /// `callMethod($service, $call, $inlineServices)`.
    fn call_service_method(
        &mut self,
        service: Value,
        call: &Value,
        inline_services: &mut InlineServices,
    ) -> Result<Value> {
        let Value::Array(call) = call else {
            return Ok(service);
        };
        let arguments = call.get(&Key::Int(1)).cloned().unwrap_or_default();
        for s in Self::get_service_conditionals(&arguments) {
            if !self.has(&s) {
                return Ok(service);
            }
        }
        for s in Self::get_initialized_conditionals(&arguments) {
            let found = self.do_get(
                &s,
                InvalidBehavior::IgnoreUninitialized,
                Some(inline_services),
                false,
            )?;
            if !found.is_some_and(|v| v.is_truthy()) {
                return Ok(service);
            }
        }

        let arguments = self.parameter_bag.resolve_value(&arguments, &[])?;
        let arguments = self.parameter_bag.unescape_value(&arguments);
        let arguments = match self.do_resolve_services(&arguments, inline_services, false)? {
            Value::Array(arguments) => arguments.values().cloned().collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let method = call.get(&Key::Int(0)).map_or_default(text);
        let result = call_method(&service, &method, &arguments)?;

        Ok(if call.get(&Key::Int(2)).is_some_and(Value::is_truthy) {
            result
        } else {
            service
        })
    }

    /// `shareService($definition, $service, $id, $inlineServices)`.
    fn share_service(
        &mut self,
        definition: &Definition,
        service: &Value,
        id: Option<&str>,
        inline_key: &str,
        inline_services: &mut InlineServices,
    ) {
        inline_services.insert(id.unwrap_or(inline_key), service.clone());

        if let Some(id) = id
            && definition.is_shared()
        {
            if definition.is_private() && self.is_compiled() {
                self.privates.insert(id, service.clone());
            } else {
                self.services.insert(id, service.clone());
            }
            if let Some(at) = self.loading.iter().position(|l| l == id) {
                self.loading.remove(at);
            }
        }
    }

    /// `new \ReflectionClass($class)` for creating an instance: the
    /// class, `None` for PHP's own `stdClass`, or the
    /// `ReflectionException`.
    fn reflect_for_creation(&self, class: &str) -> Result<Option<Arc<ClassMetadata>>> {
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
    fn call_factory(&self, factory: &Factory, arguments: &PhpArray) -> Result<Value> {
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
    fn call_static(&self, class: &str, method: &str, arguments: &PhpArray) -> Result<Value> {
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
    fn call_function(&self, name: &str, arguments: &PhpArray) -> Result<Value> {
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
    fn static_method(&self, class: &str, method: &str) -> Option<MethodMetadata> {
        let metadata = self.classes.class(class.trim_start_matches('\\'))?;
        self.classes
            .find_method(&metadata, method)
            .map(|(_, m)| m)
            .filter(|m| m.is_static && m.is_public())
    }

    /// `is_callable($callable)`.
    fn is_callable(&self, callable: &Value) -> bool {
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
    fn call_callable(&self, callable: &Value, arguments: &PhpArray) -> Result<Value> {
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
fn instantiate(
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
fn set_property(service: &Value, name: &str, value: Value) -> Result<()> {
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
