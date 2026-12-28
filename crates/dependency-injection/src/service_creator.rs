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
//! [`ServiceCreator::lazy_proxy`] is `LazyServiceInstantiator`'s proxy.
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php LazyProxy/Instantiator/LazyServiceInstantiator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use symfony_deprecation_contracts::trigger_deprecation;

use crate::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata, SharedGlobals,
    with_class_registry, with_globals,
};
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

/// The body of a closure `Closure::fromCallable()` makes.
type ClosureBody = dyn Fn(&[Value]) -> Result<Value> + Send + Sync;

/// Creates objects through a class registry.
#[derive(Clone)]
pub struct ServiceCreator {
    classes: Arc<ClassRegistry>,
    globals: Option<SharedGlobals>,
}

impl ServiceCreator {
    pub fn new(classes: Arc<ClassRegistry>) -> Self {
        Self {
            classes,
            globals: None,
        }
    }

    /// The `$_ENV` and `$_SERVER` the constructors read
    /// ([`current_globals()`](crate::class_metadata::current_globals)).
    #[must_use]
    pub fn with_globals(mut self, globals: Option<SharedGlobals>) -> Self {
        self.globals = globals;
        self
    }

    /// Runs `f`, which creates an object, with the class registry and the
    /// globals of this creator as the current ones.
    fn scoped<T>(&self, f: impl FnOnce() -> T) -> T {
        with_class_registry(&self.classes, || match &self.globals {
            Some(globals) => with_globals(globals, f),
            None => f(),
        })
    }

    pub fn class_registry(&self) -> &Arc<ClassRegistry> {
        &self.classes
    }

    /// `\Class::NAME` in a compiled container: a class constant or an
    /// enum case, from the class registry (`Error: Undefined constant`
    /// when the class does not declare it).
    pub fn constant(&self, name: &str) -> Result<Value> {
        let name = name.trim_start_matches('\\');
        let value = name.rsplit_once("::").and_then(|(class, constant)| {
            let metadata = self.classes.class(class)?;
            self.classes
                .constants(&metadata)
                .into_iter()
                .find_map(|(n, value)| (n == constant).then_some(value))
        });
        value.ok_or_else(|| {
            Error::new(
                crate::exception::ErrorKind::Other("Error".to_owned()),
                format!("Undefined constant {name}"),
            )
        })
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
        let service = self.scoped(|| instantiate(class, reflected.as_deref(), arguments))?;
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

    /// `LazyServiceInstantiator::instantiateProxy()` for service `id` of
    /// `class`: a lazy proxy whose real instance `initializer` creates on
    /// first use. The class must exist (`isProxyCandidate()`); the proxy
    /// has its methods, those of its parents and interfaces, and is an
    /// instance of all of them.
    /// The lazy proxy of a service tagged `proxy`: an object that
    /// implements `interfaces` (the tags' `interface`) and forwards their
    /// methods to the real instance, as `LazyServiceDumper::getProxyCode()`
    /// declares it; [`ServiceCreator::lazy_proxy`] when no proxy class is
    /// needed.
    ///
    /// # Errors
    ///
    /// When `class` or an interface cannot be proxied.
    pub fn lazy_interface_proxy(
        &self,
        id: &str,
        class: &str,
        interfaces: &[&str],
        initializer: impl FnOnce() -> Result<Value> + Send + 'static,
    ) -> Result<Value> {
        let definition = crate::definition::Definition::new(Some(class), PhpArray::new());
        definition.set_lazy(true);
        for interface in interfaces {
            let mut attributes = PhpArray::new();
            attributes.insert("interface", Value::from(*interface));
            definition.add_tag("proxy", attributes);
        }
        let dumper = crate::lazy_proxy::LazyServiceDumper::new(self.classes.clone(), "");
        match dumper.get_proxy_code(&definition, Some(id))? {
            Some(code) => {
                Ok(
                    ServiceObject::lazy(code.class, code.ancestors, code.methods, initializer)
                        .into_value(),
                )
            }
            None => self.lazy_proxy(id, class, initializer),
        }
    }

    pub fn lazy_proxy(
        &self,
        id: &str,
        class: &str,
        initializer: impl FnOnce() -> Result<Value> + Send + 'static,
    ) -> Result<Value> {
        // PHP's own `stdClass` is always there.
        let metadata = self.classes.class(class).or_else(|| {
            class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case("stdClass")
                .then(|| Arc::new(ClassMetadata::class("stdClass")))
        });
        let Some(metadata) = metadata else {
            return Err(Error::invalid_argument(format!(
                "Cannot instantiate lazy proxy for service \"{id}\"."
            )));
        };
        let mut methods: Vec<String> = Vec::new();
        let mut add = |c: &ClassMetadata| {
            for m in &c.methods {
                if !methods.iter().any(|n| n.eq_ignore_ascii_case(&m.name)) {
                    methods.push(m.name.clone());
                }
            }
        };
        let mut parents = Vec::new();
        let mut current = Some(metadata.clone());
        while let Some(c) = current {
            add(&c);
            current = c.parent.as_deref().and_then(|p| self.classes.class(p));
            if let Some(parent) = &current {
                parents.push(parent.name.clone());
            }
        }
        let interfaces = self.classes.interface_names(&metadata);
        for interface in &interfaces {
            if let Some(i) = self.classes.class(interface) {
                add(&i);
            }
        }
        parents.extend(interfaces);
        Ok(ServiceObject::lazy(metadata.name.clone(), parents, methods, initializer).into_value())
    }

    /// `$factory(...$arguments)`.
    pub fn call_factory(&self, factory: &Factory, arguments: &PhpArray) -> Result<Value> {
        self.scoped(|| self.do_call_factory(factory, arguments))
    }

    fn do_call_factory(&self, factory: &Factory, arguments: &PhpArray) -> Result<Value> {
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
            Factory::Method(class, method)
                if text(class).trim_start_matches('\\') == crate::closure::Closure::CLASS
                    && method.eq_ignore_ascii_case("fromCallable") =>
            {
                self.closure_from_callable(arguments.get(&Key::Int(0)).cloned().unwrap_or_default())
            }
            Factory::Method(class, method) => self.call_static(&text(class), method, arguments),
            Factory::Function(name) => match name.split_once("::") {
                Some((class, method)) => self.call_static(class, method, arguments),
                None => self.call_function(name, arguments),
            },
        }
    }

    /// `Closure::fromCallable($callable)`: a closure as it is; an object
    /// method (`[$object, $method]`, an invokable object), a static
    /// method (`'Class::method'`, `[$class, $method]`) or a function name
    /// as a closure calling it.
    pub fn closure_from_callable(&self, callable: Value) -> Result<Value> {
        use crate::closure::Closure;
        if Closure::from_value(&callable).is_some() {
            return Ok(callable);
        }
        let creator = self.clone();
        let target = callable.clone();
        let call: Box<ClosureBody> = match &target {
            Value::Array(pair) if pair.len() == 2 => {
                let first = pair.get(&Key::Int(0)).cloned().unwrap_or_default();
                let method = pair.get(&Key::Int(1)).map_or_default(text);
                if let Value::Object(_) = first {
                    Box::new(move |arguments| call_method(&first, &method, arguments))
                } else {
                    let class = text(&first);
                    Box::new(move |arguments| {
                        creator.call_static(&class, &method, &PhpArray::list(arguments.to_vec()))
                    })
                }
            }
            Value::Object(_) => {
                Box::new(move |arguments| call_method(&target, "__invoke", arguments))
            }
            Value::String(_) => {
                let name = text(&target);
                Box::new(move |arguments| {
                    let arguments = PhpArray::list(arguments.to_vec());
                    match name.split_once("::") {
                        Some((class, method)) => creator.call_static(class, method, &arguments),
                        None => creator.call_function(&name, &arguments),
                    }
                })
            }
            other => {
                return Err(Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "Closure::fromCallable(): Argument #1 ($callback) must be a valid callback, {} given",
                        other.debug_type()
                    ),
                ));
            }
        };
        let parameters = self.callable_parameters(&callable);
        let closure = Closure::from_callable(callable, call);
        Ok(Value::new_object(match parameters {
            Some(parameters) => closure.with_parameters(parameters),
            None => closure,
        }))
    }

    /// The parameters that the class registry knows of the method that
    /// `callable` calls.
    fn callable_parameters(&self, callable: &Value) -> Option<Vec<ParameterMetadata>> {
        let class_of = |value: &Value| match value {
            Value::Object(object) => object.class().to_owned(),
            name => text(name),
        };
        let (class, method) = match callable {
            Value::Array(pair) => (
                class_of(pair.get(&Key::Int(0))?),
                text(pair.get(&Key::Int(1))?),
            ),
            Value::Object(_) => (class_of(callable), "__invoke".to_owned()),
            name => {
                let name = text(name);
                let (class, method) = name.split_once("::")?;
                (class.to_owned(), method.to_owned())
            }
        };
        let class = self.classes.class(&class)?;
        let (_, method) = self.classes.find_method(&class, &method)?;
        Some(method.parameters)
    }

    /// `$service->$name = $value`, checked against the property's
    /// declared type: see [`set_property`].
    pub fn set_property(&self, service: &Value, name: &str, value: Value) -> Result<()> {
        set_property(&self.classes, service, name, value)
    }

    /// `eval(LazyClosure::getCode(...))` of a compiled container: see
    /// [`evaluate_code`](crate::argument::lazy_closure::evaluate_code).
    pub fn lazy_closure_code(
        &self,
        class: &str,
        target_class: Option<&str>,
        method: &str,
        id: Option<&str>,
        initializer: impl Fn() -> Result<Value> + Send + 'static,
    ) -> Result<Value> {
        crate::argument::lazy_closure::evaluate_code(
            &self.classes,
            class,
            target_class,
            method,
            id,
            initializer,
        )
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
            if name.eq_ignore_ascii_case("current") {
                // PHP's own `current($array)`, the factory of a lazy
                // `#[Autowire]` value: the first element, or false
                return Ok(match arguments.values().next() {
                    Some(Value::Array(array)) => {
                        array.values().next().cloned().unwrap_or(Value::Bool(false))
                    }
                    _ => Value::Bool(false),
                });
            }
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
    Ok(new_instance_without_constructor(reflected))
}

/// `newInstanceWithoutConstructor()`: an object of the class with its
/// property defaults. The static methods the metadata implements can be
/// called on it too (`$object->staticMethod()`).
pub fn new_instance_without_constructor(reflected: &ClassMetadata) -> Value {
    let mut object = ServiceObject::new(reflected.name.clone());
    for method in &reflected.methods {
        if method.is_static
            && let Some(implementation) = method.implementation.clone()
        {
            object = object.method(method.name.clone(), move |_, arguments| {
                implementation.call(&PhpArray::list(arguments.to_vec()))
            });
        }
    }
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
    object.into_value()
}

/// `$service->$name = $value`.
pub fn set_property(
    classes: &ClassRegistry,
    service: &Value,
    name: &str,
    value: Value,
) -> Result<()> {
    match crate::object::downcast::<ServiceObject>(service) {
        Some(object) => {
            let value =
                crate::typed_property::coerce_property_value(classes, object.class(), name, value)?;
            object.set_property(name, value);
            Ok(())
        }
        None => Err(php_error(format!(
            "Attempt to assign property \"{name}\" on {}",
            service.debug_type()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service_object::{initialize_lazy_object, is_uninitialized_lazy_object};

    #[test]
    fn a_lazy_proxy_needs_a_known_class() {
        let creator = ServiceCreator::new(Arc::new(ClassRegistry::new()));
        let e = creator
            .lazy_proxy("foo", "Missing", || Ok(Value::Null))
            .unwrap_err();
        assert_eq!(
            e.message(),
            "Cannot instantiate lazy proxy for service \"foo\"."
        );
    }

    #[test]
    fn a_lazy_proxy_has_the_methods_and_parents_of_its_class() {
        let mut registry = ClassRegistry::new();
        registry
            .add_class(ClassMetadata::interface("I").with_method(MethodMetadata::public("fromI")))
            .add_class(ClassMetadata::class("P").with_method(MethodMetadata::public("fromP")))
            .add_class(
                ClassMetadata::class("C")
                    .with_parent("P")
                    .with_interfaces(&["I"])
                    .with_method(MethodMetadata::public("own")),
            );
        let creator = ServiceCreator::new(Arc::new(registry));
        let proxy = creator
            .lazy_proxy("c", "C", || {
                Ok(ServiceObject::new("C")
                    .method("own", |_, _| Ok(Value::Int(1)))
                    .into_value())
            })
            .unwrap();
        for m in ["own", "fromP", "fromI"] {
            assert!(method_exists(&proxy, m), "{m}");
        }
        let object = crate::object::downcast::<ServiceObject>(&proxy).unwrap();
        assert!(object.instance_of("P") && object.instance_of("I"));
        assert!(is_uninitialized_lazy_object(&proxy));
        assert_eq!(Value::Int(1), call_method(&proxy, "own", &[]).unwrap());
        assert!(!is_uninitialized_lazy_object(&proxy));
        assert_eq!(
            "C",
            initialize_lazy_object(&proxy)
                .unwrap()
                .as_object()
                .unwrap()
                .class()
        );
    }
}
