//! Port of ContainerBuilder.php's `createService()`, `callMethod()` and
//! `shareService()`: creating a service from its definition.
//!
//! Objects are created by the class registry's
//! [`ServiceCreator`](crate::ServiceCreator) (`crate::service_creator`),
//! which the code the emitter generates uses too. Methods are called on
//! the service objects ([`call_method`]), by name, with positional
//! arguments: a method call's named arguments are passed in their order.
//!
//! A `Closure::fromCallable()` service is made from a closure or an
//! `[$object, $method]` callable.
//!
//! A lazy service is a lazy proxy of its class, or the class's lazy
//! ghost where `LazyServiceInstantiator` makes a ghost
//! (`isProxyCandidate()`) and the class registry has the class's
//! [`LazyGhost`] (Rust code of `newLazyGhost()`): the ghost is made over
//! the constructor arguments, resolved when the ghost is made (Rust has
//! no object without its parts), and its initializer does what follows
//! the construction (properties, method calls, configurator). A class
//! without such code gets a proxy of the class.
//!
//! Not created here (an error says so): `Closure::fromCallable()` of a
//! function name or a static method, and expression factories (`@=`).
//! `setFile()`'s file is not loaded: there is no PHP to load.
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, PhpString, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use super::{ContainerBuilder, InlineServices, lazy, object_creation_error};
use crate::argument::ServiceLocatorArgument;
use crate::class_metadata::{ClassKind, GhostInitializer, LazyGhost};
use crate::container_interface::InvalidBehavior;
use crate::container_link::ContainerHandle;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::lazy_proxy::{DumperInterface, LazyServiceDumper, ProxyKind};
use crate::reference::Reference;
use crate::service_creator::{Factory, set_property, spread, text};
use crate::service_object::call_method;

impl ContainerBuilder {
    /// `createService($definition, $inlineServices, $isConstructorArgument, $id)`.
    pub(super) fn create_service(
        &mut self,
        definition: &Definition,
        inline_services: &mut InlineServices,
        is_constructor_argument: bool,
        id: Option<&str>,
    ) -> Result<Value> {
        self.create_service_or_proxy(
            definition,
            inline_services,
            is_constructor_argument,
            id,
            true,
        )
    }

    /// `createService(..., $tryProxy)`: with `try_proxy`, a lazy
    /// service is a lazy proxy whose initializer creates the service
    /// through the shared builder.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's signature")]
    pub(super) fn create_service_or_proxy(
        &mut self,
        definition: &Definition,
        inline_services: &mut InlineServices,
        is_constructor_argument: bool,
        id: Option<&str>,
        try_proxy: bool,
    ) -> Result<Value> {
        // `"\0".spl_object_id($definition)`
        let inline_key = match definition.to_value() {
            Value::Object(object) => format!("\0{:p}", Arc::as_ptr(&object).cast::<()>()),
            _ => String::from("\0"),
        };
        if id.is_none()
            && let Some(service) = inline_services.get(&inline_key)
        {
            // another creation of this call made it: it may hold a handle
            crate::container_link::mark_handle();
            return Ok(service);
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
        let from_callable = matches!(&factory, Value::Array(callable)
            if callable.get(&Key::Int(0)).map(text).as_deref() == Some("Closure")
                && callable.get(&Key::Int(1)).map(text).as_deref() == Some("fromCallable"));
        let class_name = match &class {
            Value::Null => from_callable.then(|| "Closure".to_owned()),
            other => Some(text(other)),
        };
        let as_closure = class_name.as_deref() == Some("Closure");
        if from_callable && (!as_closure || definition.is_lazy()) {
            let callable = self.parameter_bag.unescape_value(
                &self
                    .parameter_bag
                    .resolve_value(&definition.argument(0)?, &[])?,
            );
            let callable = if Reference::from_value(&callable).is_some()
                || Definition::from_value(&callable).is_some()
            {
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), callable);
                pair.insert(Key::Int(1), Value::from("__invoke"));
                Value::Array(pair)
            } else {
                callable
            };
            if let Value::Array(pair) = &callable {
                let target = pair.get(&Key::Int(0)).cloned().unwrap_or_default();
                let inline_target = Definition::from_value(&target).is_some_and(|d| {
                    let key = match d.to_value() {
                        Value::Object(object) => {
                            format!("\0{:p}", Arc::as_ptr(&object).cast::<()>())
                        }
                        _ => String::from("\0"),
                    };
                    inline_services.get(&key).is_none()
                });
                if !as_closure || Reference::from_value(&target).is_some() || inline_target {
                    let method = pair.get(&Key::Int(1)).map_or_default(text);
                    let proxy = self.lazy_closure_service(
                        class_name.as_deref().unwrap_or("Closure"),
                        id,
                        lazy::LazyCallable { target, method },
                    )?;
                    self.share_service(definition, &proxy, id, &inline_key, inline_services);
                    return Ok(proxy);
                }
            }
        }
        // the initializer of a lazy proxy, which the builder already shares
        let proxied = definition.is_lazy() && !from_callable && !try_proxy;
        let real_service = self
            .proxy_instantiator
            .as_ref()
            .is_some_and(|instantiator| instantiator.creates_real_service());
        let mut ghost = None;
        if definition.is_lazy() && !from_callable && !real_service {
            if !try_proxy {
                // the proxy's initializer: the real service
            } else if let Some(shared) = self.handle()
                && let Some(lazy_ghost) = self.lazy_ghost(definition, class_name.as_deref(), id)?
            {
                // the ghost, made below over the constructor arguments
                ghost = Some((lazy_ghost, shared));
            } else if let Some(shared) = self.handle() {
                let class = class_name.clone().unwrap_or_default();
                let real = definition.clone();
                let real_id = id.map(str::to_owned);
                let initializer = move || {
                    let builder = lazy::upgrade(&shared)?;
                    lazy::with_locked(&builder, |builder| {
                        let mut inline = InlineServices::new();
                        builder.create_service_or_proxy(
                            &real,
                            &mut inline,
                            true,
                            real_id.as_deref(),
                            false,
                        )
                    })
                };
                // the `interface` of each `proxy` tag: a proxy of those
                let interfaces: Vec<String> = definition
                    .tag("proxy")
                    .values()
                    .filter_map(|tag| {
                        tag.as_array()?
                            .get(&Key::from("interface"))?
                            .to_php_string()
                    })
                    .map(|interface| interface.to_string_lossy().into_owned())
                    .collect();
                let proxy = if interfaces.is_empty() {
                    self.creator()
                        .lazy_proxy(id.unwrap_or(&class), &class, initializer)?
                } else {
                    let interfaces: Vec<&str> = interfaces.iter().map(String::as_str).collect();
                    self.creator().lazy_interface_proxy(
                        id.unwrap_or(&class),
                        &class,
                        &interfaces,
                        initializer,
                    )?
                };
                self.share_service(definition, &proxy, id, &inline_key, inline_services);
                return Ok(proxy);
            } else {
                return Err(object_creation_error(&format!(
                    "Creating the lazy service \"{shown}\" (a proxy) of a builder that is not shared"
                )));
            }
        }

        let mut expression_factory = None;
        let factory = match &factory {
            _ if from_callable => None,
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
                expression_factory = Some(PhpString::from(&name.as_bytes()[2..]));
                None
            }
            Value::String(name) => Some(Factory::Function(name.to_string_lossy().into_owned())),
            _ => {
                return Err(Error::runtime(format!(
                    "Cannot create service \"{shown}\" because of invalid factory."
                )));
            }
        };

        let arguments = if expression_factory.is_some() {
            Value::Array(PhpArray::list([ServiceLocatorArgument::new(
                definition.arguments(),
            )
            .to_value()]))
        } else {
            Value::Array(definition.arguments())
        };
        let arguments = self.parameter_bag.resolve_value(&arguments, &[])?;
        let arguments = self.run_time_envs(arguments)?;
        let arguments = self.parameter_bag.unescape_value(&arguments);
        // An expression factory's `args` locator resolves its services
        // when the expression asks for them.
        let arguments = if expression_factory.is_some() {
            arguments
        } else {
            self.do_resolve_services(&arguments, inline_services, is_constructor_argument)?
        };

        if let Some(id) = id
            && !proxied
            && definition.is_shared()
            && let Some(service) = self.services.get(id).or_else(|| self.privates.get(id))
        {
            return Ok(service);
        }

        let arguments = spread(match arguments {
            Value::Array(arguments) => arguments,
            _ => PhpArray::new(),
        });

        if let Some((lazy_ghost, shared)) = ghost {
            let real = definition.clone();
            let initializer: GhostInitializer = Arc::new(move |ghost: &Value| {
                let builder = lazy::upgrade(&shared)?;
                lazy::with_locked(&builder, |builder| builder.initialize_ghost(&real, ghost))
            });
            let class = text(&class);
            if !definition.is_deprecated()
                && let Some(reflected) = self.creator().reflect_for_creation(&class)?
                && crate::service_creator::is_deprecated_class(&reflected)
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
            let proxy = self.parked(|| lazy_ghost.new_lazy_ghost(&arguments, initializer))?;
            self.share_service(definition, &proxy, id, &inline_key, inline_services);
            return Ok(proxy);
        }

        let service = if let Some(expression) = expression_factory {
            let locator = arguments
                .values()
                .next()
                .and_then(ServiceLocatorArgument::from_value)
                .map_or_default(|locator| locator.values());
            self.evaluate_expression(expression, Some(&locator))?
        } else {
            let creator = self.creator();
            match &factory {
                None if from_callable => closure_from_callable(&arguments, &self.creator())?,
                // `[$this, 'getResetMap']`: the builder's own protected
                // method, called from its scope.
                Some(Factory::Method(target, method))
                    if method.eq_ignore_ascii_case("getResetMap") && self.is_this(target) =>
                {
                    self.get_reset_map().into_value()
                }
                Some(factory) => self.parked(|| {
                    creator.create_with_factory(
                        shown,
                        factory,
                        &arguments,
                        definition.is_deprecated(),
                    )
                })?,
                None => self.parked(|| {
                    creator.create_instance(
                        shown,
                        &text(&class),
                        &arguments,
                        definition.is_deprecated(),
                    )
                })?,
            }
        };

        // a proxy's real instance is not shared: the proxy is
        let id = if proxied { None } else { id };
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

    /// The class's [`LazyGhost`] when `LazyServiceInstantiator` makes
    /// the lazy `definition` of `class` a ghost: `isProxyCandidate()` of
    /// `(clone $definition)->setClass($class)` gives `$asGhostObject`.
    fn lazy_ghost(
        &self,
        definition: &Definition,
        class: Option<&str>,
        id: Option<&str>,
    ) -> Result<Option<LazyGhost>> {
        let Some(class) = class else {
            return Ok(None);
        };
        let Some(lazy_ghost) = self
            .classes
            .class(class)
            .and_then(|metadata| metadata.lazy_ghost.clone())
        else {
            return Ok(None);
        };
        let candidate = definition.clone_object();
        candidate.set_class(Some(class));
        let dumper = LazyServiceDumper::new(self.classes.clone(), "");
        Ok(
            (dumper.is_proxy_candidate(&candidate, Some(id.unwrap_or(class)))?
                == Some(ProxyKind::Ghost))
            .then_some(lazy_ghost),
        )
    }

    /// The initializer of a lazy ghost (`createService($definition,
    /// $inlineServices, true, $id, $ghost)`): what follows the
    /// construction, done on the ghost, which the builder already shares.
    fn initialize_ghost(&mut self, definition: &Definition, ghost: &Value) -> Result<()> {
        let inline_key = match definition.to_value() {
            Value::Object(object) => format!("\0{:p}", Arc::as_ptr(&object).cast::<()>()),
            _ => String::from("\0"),
        };
        let mut inline_services = InlineServices::new();
        self.set_up_service(
            definition,
            ghost.clone(),
            None,
            &inline_key,
            &mut inline_services,
        )?;
        Ok(())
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
        let properties = self.run_time_envs(properties)?;
        let properties = self.parameter_bag.unescape_value(&properties);
        if let Value::Array(properties) =
            self.do_resolve_services(&properties, inline_services, false)?
        {
            for (name, value) in properties.iter() {
                set_property(
                    &self.classes,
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
            if !self.creator().is_callable(&callable) {
                return Err(Error::invalid_argument(format!(
                    "The configure callable for class \"{}\" is not a callable.",
                    service.debug_type()
                )));
            }
            let creator = self.creator();
            self.parked(|| creator.call_callable(&callable, &PhpArray::list([service.clone()])))?;
        }

        let reset_tags = definition.tag("container.tracked_for_reset");
        if !reset_tags.is_empty() {
            // array_column($resetTags, 'method')
            let methods = reset_tags
                .values()
                .filter_map(|tag| match tag {
                    Value::Array(tag) => tag
                        .get(&Key::from("method"))
                        .map(crate::services_resetter::ResetMethod::from_value),
                    _ => None,
                })
                .collect();
            self.track_for_reset(&service, methods);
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
        let arguments = self.run_time_envs(arguments)?;
        let arguments = self.parameter_bag.unescape_value(&arguments);
        let arguments = match self.do_resolve_services(&arguments, inline_services, false)? {
            Value::Array(arguments) => arguments.values().cloned().collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let method = call.get(&Key::Int(0)).map_or_default(text);
        let result = self.parked(|| call_method(&service, &method, &arguments))?;

        Ok(if call.get(&Key::Int(2)).is_some_and(Value::is_truthy) {
            result
        } else {
            service
        })
    }

    /// The shared builder a lazy closure resolves its target through.
    fn shared_for_lazy_closure(&self) -> Result<ContainerHandle<std::sync::Mutex<Self>>> {
        self.handle().ok_or_else(|| {
            object_creation_error("Creating a lazy closure of a builder that is not shared")
        })
    }

    /// `LazyClosure::getCode($initializer, $callable, $class, $this, $id)`,
    /// evaluated: the lazy closure (`$class` is `Closure`) or the adapter
    /// of the `$class` interface that calls `$callable` (`[$target,
    /// $method]`, the target a reference or a definition). Its checks run
    /// first; creating the value needs a shared builder.
    pub fn lazy_closure(
        &mut self,
        callable: &PhpArray,
        class: &str,
        id: Option<&str>,
    ) -> Result<Value> {
        let target = callable.get(&Key::Int(0)).cloned().unwrap_or_default();
        let method = callable.get(&Key::Int(1)).map_or_default(text);
        self.lazy_closure_service(class, id, lazy::LazyCallable { target, method })
    }

    /// `LazyClosure::getCode()` for a `Closure::fromCallable()` service of
    /// `class` (`Closure`: a closure; else an adapter of that interface),
    /// evaluated as `createService()` does.
    fn lazy_closure_service(
        &mut self,
        class: &str,
        id: Option<&str>,
        callable: lazy::LazyCallable,
    ) -> Result<Value> {
        let for_id = id.map_or_else(String::new, |id| format!(" for service \"{id}\""));
        if class == "Closure" {
            let target_class = if let Some(reference) = Reference::from_value(&callable.target) {
                self.find_definition(reference.id())?.class()
            } else {
                Definition::from_value(&callable.target).and_then(|d| d.class())
            };
            let target_class = target_class
                .map(|c| {
                    self.parameter_bag
                        .resolve_value(&Value::from(c), &[])
                        .map(|v| text(&v))
                })
                .transpose()?;
            let reflected = self.get_reflection_class(target_class.as_deref(), false)?;
            crate::argument::lazy_closure::check_callable(
                &self.class_registry(),
                reflected.as_deref(),
                target_class.as_deref(),
                &callable.method,
                &for_id,
            )?;
            return Ok(lazy::lazy_closure(
                self.shared_for_lazy_closure()?,
                callable,
            ));
        }
        let reflected = self.get_reflection_class(Some(class), false)?;
        let Some(interface) = reflected.filter(|r| r.kind == ClassKind::Interface) else {
            return Err(Error::runtime(format!(
                "Cannot create adapter{for_id} because \"{class}\" is not an interface."
            )));
        };
        let registry = self.class_registry();
        let mut interfaces = vec![interface.name.clone()];
        interfaces.extend(registry.interface_names(&interface));
        let mut methods: Vec<String> = Vec::new();
        for name in &interfaces {
            let declared = if name == &interface.name {
                Some(Arc::clone(&interface))
            } else {
                registry.class(name)
            };
            for method in declared.iter().flat_map(|c| c.methods.iter()) {
                if !methods.iter().any(|m| m.eq_ignore_ascii_case(&method.name)) {
                    methods.push(method.name.clone());
                }
            }
        }
        let [method] = <[String; 1]>::try_from(methods).map_err(|_| {
            Error::runtime(format!(
                "Cannot create adapter{for_id} because interface \"{class}\" doesn't have exactly one method."
            ))
        })?;
        Ok(lazy::lazy_adapter(
            self.shared_for_lazy_closure()?,
            &interface.name,
            interfaces,
            method,
            callable,
        ))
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
                self.privates.store(id, service.clone());
            } else {
                self.services.store(id, service.clone());
            }
            if let Some(at) = self.loading.iter().position(|l| l == id) {
                self.loading.remove(at);
            }
        }
    }
}

/// `Closure::fromCallable($callable)`: a closure as it is, or an
/// `[$object, $method]` array as a closure calling the method.
fn closure_from_callable(
    arguments: &PhpArray,
    creator: &crate::service_creator::ServiceCreator,
) -> Result<Value> {
    let callable = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    if crate::closure::Closure::from_value(&callable).is_some() {
        return Ok(callable);
    }
    if let Value::Array(pair) = &callable
        && pair.len() == 2
        && let (Some(object @ Value::Object(_)), Some(Value::String(method))) =
            (pair.get(&Key::Int(0)), pair.get(&Key::Int(1)))
    {
        let object = object.clone();
        let method = method.to_string_lossy().into_owned();
        return Ok(Value::new_object(crate::closure::Closure::from_callable(
            callable.clone(),
            move |arguments| call_method(&object, &method, arguments),
        )));
    }
    if let Value::Object(_) = &callable {
        // an invokable object: its `__invoke()`
        let object = callable.clone();
        return Ok(Value::new_object(crate::closure::Closure::from_callable(
            callable,
            move |arguments| call_method(&object, "__invoke", arguments),
        )));
    }
    // a function or a static method, through the class registry
    creator.closure_from_callable(callable)
}
