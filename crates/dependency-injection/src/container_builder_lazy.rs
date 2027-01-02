//! Port of ContainerBuilder.php's `doResolveServices()` for a
//! `ServiceClosureArgument` (a closure), an `IteratorArgument` (a
//! `RewindableGenerator`) and a `ServiceLocatorArgument` (an
//! `Argument\ServiceLocator`): each resolves its services later, through
//! the builder (`$this` in upstream's closures), here the shared builder
//! the kernel holds. `service_container` (`$this` as a service) is that
//! shared builder too.
//!
//! Each run of the generator resolves with the inline services of the
//! call that created it (`use (&$inlineServices)`). The builder is
//! locked for each value; while it creates a service, the value is
//! resolved through the builder parked by that creation (`park`).
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php

use std::sync::{Arc, Mutex, TryLockError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{ContainerBuilder, InlineServices};
use crate::argument::RewindableGenerator;
use crate::closure::Closure;
use crate::container_interface::InvalidBehavior;
use crate::container_link::ContainerHandle;
use crate::exception::{Error, Result};
use crate::reference::Reference;
use crate::service_locator::{ArgumentFactory, ServiceLocator};

/// How what is created here holds the shared builder.
type Handle = ContainerHandle<Mutex<ContainerBuilder>>;

/// `f` on the shared builder: the one parked on this thread while it
/// creates a service ([`super::park`]), else the builder locked.
pub(super) fn with_locked<R>(
    builder: &Arc<Mutex<ContainerBuilder>>,
    f: impl FnOnce(&mut ContainerBuilder) -> Result<R>,
) -> Result<R> {
    let f = match super::park::with_parked(builder, f) {
        Ok(result) => return result,
        Err(f) => f,
    };
    match builder.try_lock() {
        Ok(mut guard) => f(&mut guard),
        Err(TryLockError::Poisoned(poisoned)) => f(&mut poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => Err(busy()),
    }
}

fn busy() -> Error {
    Error::logic(
        "Resolving a service of an iterator or a service locator while the container builder is busy (inside the creation of a service) is not supported by this build-time port.",
    )
}

pub(super) fn upgrade(shared: &Handle) -> Result<Arc<Mutex<ContainerBuilder>>> {
    shared.upgrade().ok_or_else(|| {
        Error::logic("The container builder this argument resolves through is gone.")
    })
}

/// Whether `$value` is skipped: an `IGNORE_ON_INVALID_REFERENCE`
/// reference to a missing service, or an
/// `IGNORE_ON_UNINITIALIZED_REFERENCE` one to a service not created yet.
fn skipped(
    builder: &mut ContainerBuilder,
    value: &Value,
    inline: &mut InlineServices,
) -> Result<bool> {
    for id in ContainerBuilder::get_service_conditionals(value) {
        if !builder.knows(&id) {
            return Ok(true);
        }
    }
    for id in ContainerBuilder::get_initialized_conditionals(value) {
        let service = builder.do_get(
            &id,
            InvalidBehavior::IgnoreUninitialized,
            Some(inline),
            false,
        )?;
        if !service.is_some_and(|s| s.is_truthy()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// One run of the generator: the values not skipped, resolved one at a
/// time.
struct Run {
    builder: Handle,
    values: std::vec::IntoIter<(Key, Value)>,
    inline: InlineServices,
    /// `inline` is this run's own.
    own_inline: bool,
}

impl Run {
    fn next_value(&mut self) -> Result<Option<(Value, Value)>> {
        // ended (also after an error): the builder is not needed again
        if self.values.as_slice().is_empty() {
            return Ok(None);
        }
        let builder = upgrade(&self.builder)?;
        let (values, inline) = (&mut self.values, &mut self.inline);
        let own_inline = &mut self.own_inline;
        with_locked(&builder, |builder| {
            // A builder that its services keep cannot empty the captured
            // array when it is dropped, so nothing is put in it.
            if builder.services.outlives() && !std::mem::replace(own_inline, true) {
                *inline = InlineServices::new();
            }
            for (key, value) in values.by_ref() {
                // The dumped generator calls the services' own methods.
                if builder.dumped {
                    *inline = InlineServices::new();
                }
                if skipped(builder, &value, inline)? {
                    continue;
                }
                let resolved = builder.do_resolve_services(&value, inline, false)?;
                return Ok(Some((Value::from(key), resolved)));
            }
            Ok(None)
        })
    }
}

impl Iterator for Run {
    type Item = Result<(Value, Value)>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_value() {
            Ok(Some(pair)) => Some(Ok(pair)),
            Ok(None) => None,
            Err(error) => {
                self.values = Vec::new().into_iter();
                Some(Err(error))
            }
        }
    }
}

/// `new RewindableGenerator(function () { foreach (...) yield $k =>
/// $this->doResolveServices($v); }, function (): int { ... })`.
pub(super) fn rewindable_generator(
    shared: Handle,
    values: &PhpArray,
    inline: InlineServices,
) -> Value {
    let pairs: Arc<Vec<(Key, Value)>> =
        Arc::new(values.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    let generator = {
        let shared = shared.clone();
        let pairs = pairs.clone();
        move || -> Box<dyn Iterator<Item = Result<(Value, Value)>>> {
            Box::new(Run {
                builder: shared.clone(),
                values: pairs.as_ref().clone().into_iter(),
                inline: inline.clone(),
                own_inline: false,
            })
        }
    };
    let count = move || -> Result<i64> {
        let builder = upgrade(&shared)?;
        with_locked(&builder, |builder| {
            let mut inline = InlineServices::new();
            let mut count = 0;
            for (_, value) in pairs.iter() {
                if !skipped(builder, value, &mut inline)? {
                    count += 1;
                }
            }
            Ok(count)
        })
    };
    RewindableGenerator::with_count_callback(generator, count).into_value()
}

/// `new ServiceLocator($this->resolveServices(...), $refs, $types)`:
/// each entry `[$v, null]`, typed by its `TypedReference`'s type or `?`.
pub(super) fn service_locator(shared: Handle, values: &PhpArray) -> Value {
    let mut refs = Vec::new();
    let mut types = Vec::new();
    for (key, value) in values.iter() {
        let key = String::from_utf8_lossy(&key.bytes()).into_owned();
        let declared = Reference::from_value(value)
            .and_then(Reference::type_)
            .unwrap_or("?")
            .to_owned();
        refs.push((key.clone(), vec![value.clone(), Value::Null]));
        types.push((key, declared));
    }
    let factory: ArgumentFactory = Arc::new(move |arguments: &[Value]| {
        let builder = upgrade(&shared)?;
        with_locked(&builder, |builder| {
            builder.resolve_services(arguments.first().unwrap_or(&Value::Null))
        })
    });
    ServiceLocator::argument(factory, refs, Some(types)).into_value()
}

/// `fn () => $this->resolveServices($reference)`.
pub(super) fn service_closure(shared: Handle, reference: Value) -> Value {
    Closure::object(move |_| {
        let builder = upgrade(&shared)?;
        with_locked(&builder, |builder| builder.resolve_services(&reference))
    })
}

/// `new EnvClosure(fn () =>
/// $this->getParameterBag()->unescapeValue($this->resolveEnvPlaceholders($expr,
/// true)), $default)`: the object when `stringable`, else its `__invoke(...)`.
pub(super) fn env_closure(shared: Handle, expr: String, default: Value, stringable: bool) -> Value {
    let env_closure = crate::argument::EnvClosure::new(
        move || {
            let builder = upgrade(&shared)?;
            with_locked(&builder, |builder| {
                let value = builder.resolve_env_placeholders(
                    Value::from(expr.as_str()),
                    &crate::container_builder::EnvFormat::Resolve,
                    None,
                )?;
                Ok(builder.get_parameter_bag().unescape_value(&value))
            })
        },
        default,
    );
    if stringable {
        return Value::new_object(env_closure);
    }
    Closure::object(move |_| env_closure.invoke())
}

/// `Symfony\Component\DependencyInjection\ContainerBuilder`.
const CONTAINER_BUILDER_CLASS: &str = "Symfony\\Component\\DependencyInjection\\ContainerBuilder";

/// `$this` as a service (`service_container`): the shared builder, whose
/// container methods are called by name.
#[derive(Debug)]
struct SharedBuilder(Handle);

impl SharedBuilder {
    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value> {
        let text = |i: usize| {
            arguments
                .get(i)
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        };
        let shared = upgrade(&self.0)?;
        // What reads env vars runs unlocked: the processors are services.
        match name.to_ascii_lowercase().as_str() {
            "getenv" => return super::env::get_env(&shared, &text(0)),
            "getparameter" => {
                return crate::container_interface::ContainerInterface::get_parameter(
                    &*shared,
                    &text(0),
                );
            }
            _ => {}
        }
        with_locked(&shared, |builder| {
            Self::call_on(builder, name, arguments, &text)
        })
    }

    fn call_on(
        builder: &mut ContainerBuilder,
        name: &str,
        arguments: &[Value],
        text: &dyn Fn(usize) -> String,
    ) -> Result<Value> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "get" => {
                let behavior = match arguments.get(1) {
                    Some(Value::Int(i)) => {
                        InvalidBehavior::from_int(*i).unwrap_or(InvalidBehavior::Exception)
                    }
                    _ => InvalidBehavior::Exception,
                };
                builder.get(&text(0), behavior)?.unwrap_or_default()
            }
            "set" => {
                let service = arguments
                    .get(1)
                    .cloned()
                    .filter(|v| !matches!(v, Value::Null));
                builder.set(&text(0), service)?;
                Value::Null
            }
            "reset" => {
                builder.reset();
                Value::Null
            }
            "iscompiled" => Value::Bool(builder.is_compiled()),
            "getserviceids" => Value::Array(PhpArray::list(
                builder.get_service_ids().into_iter().map(Value::from),
            )),
            "has" => Value::Bool(builder.has(&text(0))),
            "initialized" => Value::Bool(builder.initialized(&text(0))),
            "hasparameter" => Value::Bool(builder.has_parameter(&text(0))),
            "getremovedids" => {
                let mut ids = PhpArray::new();
                for (id, _) in builder.get_removed_ids().iter() {
                    ids.insert(id, Value::Bool(true));
                }
                Value::Array(ids)
            }
            _ => {
                return Err(Error::new(
                    crate::exception::ErrorKind::Other("Error".to_owned()),
                    format!("Call to undefined method {CONTAINER_BUILDER_CLASS}::{name}()"),
                ));
            }
        })
    }
}

impl php2rs_compatibility_tools::value::value::PhpObject for SharedBuilder {
    fn class(&self) -> &str {
        CONTAINER_BUILDER_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CONTAINER_BUILDER_CLASS,
            super::CONTAINER_CLASS,
            crate::container_interface::CONTAINER_INTERFACE,
            "Psr\\Container\\ContainerInterface",
            "Symfony\\Component\\DependencyInjection\\TaggedContainerInterface",
            "Symfony\\Contracts\\Service\\ResetInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "get",
            "set",
            "reset",
            "isCompiled",
            "getServiceIds",
            "has",
            "initialized",
            "hasParameter",
            "getParameter",
            "getEnv",
            "getRemovedIds",
        ]
        .map(String::from)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        Some(
            self.call(name, arguments)
                .map_err(crate::exception::to_thrown),
        )
    }
}

/// The shared builder a `service_container` value is, while it is alive.
pub(super) fn shared_builder(value: &Value) -> Option<Arc<Mutex<ContainerBuilder>>> {
    crate::object::downcast::<SharedBuilder>(value).and_then(|b| b.0.upgrade())
}

/// The handle in a `service_container` value, for another service.
pub(super) fn handle_of(value: &Value) -> Option<Handle> {
    let shared = crate::object::downcast::<SharedBuilder>(value)?;
    crate::container_link::mark_handle();
    Some(shared.0.clone())
}

/// `service_container`: the shared builder as an object.
pub(super) fn container(shared: Handle) -> Arc<dyn php2rs_compatibility_tools::value::PhpObject> {
    Arc::new(SharedBuilder(shared))
}

/// What a lazy closure resolves and calls: `$callable[0]` (a reference
/// or an inline definition) and `$callable[1]`.
pub(super) struct LazyCallable {
    pub(super) target: Value,
    pub(super) method: String,
}

impl LazyCallable {
    /// `$this->service`: the target, resolved through the shared builder;
    /// a class name (a static method's callable) is an instance of it
    /// made without its constructor.
    fn resolve(&self, shared: &Handle) -> Result<Value> {
        let builder = upgrade(shared)?;
        with_locked(&builder, |builder| self.resolve_in(builder))
    }

    fn resolve_in(&self, builder: &mut ContainerBuilder) -> Result<Value> {
        match builder.resolve_services(&self.target)? {
            Value::String(class) => {
                let class = class.to_string_lossy().into_owned();
                let reflected = builder.class_registry().class(&class).map_or_else(
                    || crate::class_metadata::ClassMetadata::class(&class),
                    |c| (*c).clone(),
                );
                Ok(crate::service_creator::new_instance_without_constructor(
                    &reflected,
                ))
            }
            service => Ok(service),
        }
    }
}

/// `LazyClosure::getCode()` evaluated as a closure (`$class` is
/// `Closure`): `$callable[1]` of the target, resolved on each call.
pub(super) fn lazy_closure(shared: Handle, callable: LazyCallable) -> Value {
    Closure::object(move |arguments| {
        let service = callable.resolve(&shared)?;
        crate::service_object::call_method(&service, &callable.method, arguments)
    })
}

/// `LazyClosure::getCode()` evaluated as an adapter: an object of the
/// one-method `interface` (`interfaces` are it and those it extends)
/// whose method calls `$callable[1]` of the target, resolved on the first
/// call. With the same method name it is a lazy proxy of the target, so
/// `initializeLazyObject()` gives the target.
pub(super) fn lazy_adapter(
    shared: Handle,
    interface: &str,
    interfaces: Vec<String>,
    interface_method: String,
    callable: LazyCallable,
) -> Value {
    if interface_method.eq_ignore_ascii_case(&callable.method) {
        return crate::service_object::ServiceObject::lazy(
            interface,
            interfaces,
            vec![interface_method],
            move || callable.resolve(&shared),
        )
        .into_value();
    }
    let service: Arc<std::sync::OnceLock<Value>> = Arc::default();
    let method = callable.method.clone();
    let target = {
        let service = Arc::clone(&service);
        move || -> Result<Value> {
            if let Some(target) = service.get() {
                return Ok(target.clone());
            }
            let resolved = callable.resolve(&shared)?;
            Ok(service.get_or_init(|| resolved).clone())
        }
    };
    let target = Arc::new(target);
    // `new class(...) extends LazyClosure implements $interface`.
    let mut adapter = crate::service_object::ServiceObject::new(interface)
        .implements(crate::argument::lazy_closure::LazyClosure::CLASS);
    for name in interfaces {
        adapter = adapter.implements(name);
    }
    let get_target = Arc::clone(&target);
    adapter
        .method(interface_method, move |_, arguments| {
            crate::service_object::call_method(&target()?, &method, arguments)
        })
        // `LazyClosure::__get()`: only `service` can be read.
        .method("__get", move |_, arguments| {
            let name = arguments
                .first()
                .map_or_else(String::new, crate::service_creator::text);
            if name != "service" {
                return Err(Error::invalid_argument(format!(
                    "Cannot read property \"{name}\" from a lazy closure."
                )));
            }
            get_target()
        })
        .into_value()
}
