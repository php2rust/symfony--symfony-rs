//! The run-time classes of console's services (`Resources/config/console.php`)
//! for a container's class registry: `console.argument_resolver` and its
//! value resolvers, as PHP values a container holds.
//!
//! A value resolver service is a [`ValueResolverObject`] and the argument
//! resolver an [`ArgumentResolverObject`]. The argument resolver takes its
//! value resolvers from the container's iterator when it first resolves
//! arguments, as PHP's `foreach` reaches them then, not when the
//! container makes it.
//!
//! `UidValueResolver` is symfony-uid's (it depends on console).
//! `MapInputValueResolver` validates with the validator
//! service only through [`map_input_value_resolver`]'s `validator_of`
//! (`FrameworkBundle` gives symfony/validator's).
//!
//! Upstream: symfony/console Resources/config/console.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_console::argument_resolver::argument_resolver::{
    ArgumentResolver, ArgumentResolverInterface, KeyedResolver, NamedResolvers,
};
use symfony_console::argument_resolver::traceable_argument_resolver::TraceableArgumentResolver;
use symfony_console::argument_resolver::value_resolver::backed_enum_value_resolver::BackedEnumValueResolver;
use symfony_console::argument_resolver::value_resolver::builtin_type_value_resolver::BuiltinTypeValueResolver;
use symfony_console::argument_resolver::value_resolver::date_time_value_resolver::{
    DateTimeValueResolver, ResolverClock,
};
use symfony_console::argument_resolver::value_resolver::default_value_resolver::DefaultValueResolver;
use symfony_console::argument_resolver::value_resolver::input_file_value_resolver::InputFileValueResolver;
use symfony_console::argument_resolver::value_resolver::map_input_value_resolver::{
    InputValidator, MapInputValueResolver,
};
use symfony_console::argument_resolver::value_resolver::service_value_resolver::ServiceValueResolver;
use symfony_console::argument_resolver::value_resolver::traceable_value_resolver::TraceableValueResolver;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::argument_resolver::value_resolver::variadic_value_resolver::VariadicValueResolver;
use symfony_console::command::invokable_command::Function;
use symfony_console::exception::{ConsoleError, Result as ConsoleResult};
use symfony_console::input::input::Input;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_stopwatch::Stopwatch;
use symfony_uid::uid_value_resolver::UidValueResolver;

use crate::VALUE_RESOLVER_INTERFACE;
use crate::lazy_command::console_error;

/// `ArgumentResolver::class`.
pub const ARGUMENT_RESOLVER: &str = ArgumentResolver::CLASS;
/// `ArgumentResolverInterface::class`.
pub const ARGUMENT_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolverInterface";
/// `UidValueResolver::class`.
pub const UID_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\UidValueResolver";
/// `InputFileValueResolver::class`.
pub const INPUT_FILE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\InputFileValueResolver";
/// `MapInputValueResolver::class`.
pub const MAP_INPUT_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\MapInputValueResolver";

/// A value resolver service.
pub struct ValueResolverObject(pub Arc<dyn ValueResolverInterface>);

impl std::fmt::Debug for ValueResolverObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ValueResolverObject")
            .field(&self.0.class())
            .finish()
    }
}

impl ValueResolverObject {
    /// The resolver as a PHP value.
    pub fn value(resolver: impl ValueResolverInterface + 'static) -> Value {
        Value::new_object(Self(Arc::new(resolver)))
    }

    /// The resolver a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn ValueResolverInterface>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for ValueResolverObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.0.class().eq_ignore_ascii_case(class)
            || class.eq_ignore_ascii_case(VALUE_RESOLVER_INTERFACE)
    }
}

/// An argument resolver service: `console.argument_resolver`.
#[derive(Clone)]
pub struct ArgumentResolverObject(pub Arc<dyn ArgumentResolverInterface>);

impl std::fmt::Debug for ArgumentResolverObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ArgumentResolverObject")
    }
}

impl ArgumentResolverObject {
    /// The argument resolver a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn ArgumentResolverInterface>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for ArgumentResolverObject {
    fn class(&self) -> &str {
        ARGUMENT_RESOLVER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(ARGUMENT_RESOLVER)
            || class.eq_ignore_ascii_case(ARGUMENT_RESOLVER_INTERFACE)
    }
}

/// A `clock` service object as the clock `DateTimeValueResolver` takes:
/// `now()` is the object's `now` method.
#[derive(Debug)]
struct ValueClock(Value);

impl ValueClock {
    /// The clock of a `Psr\Clock\ClockInterface` object that has a `now`
    /// method; `None` for `null` or another value.
    fn of(value: &Value) -> Option<Self> {
        let Value::Object(object) = value else {
            return None;
        };
        (object.instance_of("Psr\\Clock\\ClockInterface")
            && object
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case("now")))
        .then(|| Self(value.clone()))
    }
}

impl symfony_clock::PsrClockInterface for ValueClock {
    /// The date `now()` returns; the system time if it returns no date.
    fn now(&self) -> symfony_clock::php::DateTimeImmutable {
        self.0
            .as_object()
            .and_then(|object| object.call_method("now", &[]))
            .and_then(std::result::Result::ok)
            .and_then(|now| symfony_clock::php::object::date_of(&now))
            .unwrap_or_else(symfony_clock::php::DateTimeImmutable::now)
    }
}

/// The argument at `position` (or named `name`) of a constructor call.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {type_name}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The object a PHP value holds, as the `Arc` that shares it.
fn arc_of<T: PhpObject>(value: &Value) -> Option<Arc<T>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
    any.downcast::<T>().ok()
}

/// One value resolver of an iterable, with its name (a string key).
fn value_resolver_entry(key: &Value, resolver: &Value) -> ConsoleResult<KeyedResolver> {
    // a lazy service's proxy: its real instance, made now
    let resolver = initialize_lazy_object(resolver).map_err(|e| console_error(&e))?;
    let Some(resolver) = ValueResolverObject::of(&resolver) else {
        return Err(ConsoleError::Other {
            class: "TypeError".to_owned(),
            message: format!(
                "{ARGUMENT_RESOLVER}::getArguments(): a value resolver must implement {VALUE_RESOLVER_INTERFACE}, {} given",
                resolver.debug_type()
            ),
        });
    };
    let name = match key {
        Value::String(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
        _ => None,
    };
    Ok((name, resolver))
}

/// The value resolvers of an iterable argument (a `RewindableGenerator`
/// or an array), with their keys: a string key names the resolver.
fn value_resolvers(value: &Value) -> ConsoleResult<Vec<KeyedResolver>> {
    let mut pairs = Vec::new();
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        for pair in generator.get_iterator() {
            pairs.push(pair.map_err(|e| console_error(&e))?);
        }
    } else if let Some(array) = value.as_array() {
        for (key, resolver) in array.iter() {
            let key = match key {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            };
            pairs.push((key, resolver.clone()));
        }
    }
    pairs
        .iter()
        .map(|(key, resolver)| value_resolver_entry(key, resolver))
        .collect()
}

/// The named resolvers of a `ServiceLocator` argument, made when asked
/// for.
struct LocatorResolvers(Arc<ServiceLocator>);

impl NamedResolvers for LocatorResolvers {
    fn has(&self, name: &str) -> bool {
        self.0.has(name)
    }

    fn get(&self, name: &str) -> ConsoleResult<Arc<dyn ValueResolverInterface>> {
        let value = self.0.get(name).map_err(|e| console_error(&e))?;
        let value = initialize_lazy_object(&value).map_err(|e| console_error(&e))?;
        ValueResolverObject::of(&value).ok_or_else(|| ConsoleError::Other {
            class: "Error".to_owned(),
            message: format!(
                "The value resolver \"{name}\" is not a {VALUE_RESOLVER_INTERFACE}: {} given.",
                value.debug_type()
            ),
        })
    }

    fn provided(&self) -> Vec<String> {
        self.0
            .get_provided_services()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }
}

/// `new ArgumentResolver($argumentValueResolvers, $namedResolvers)` over
/// the container's iterator, made at the first `getArguments()`.
struct LazyArgumentResolver {
    resolvers: Value,
    named: Option<Arc<dyn NamedResolvers>>,
    resolver: OnceLock<ArgumentResolver>,
}

impl LazyArgumentResolver {
    fn resolver(&self) -> ConsoleResult<&ArgumentResolver> {
        if let Some(resolver) = self.resolver.get() {
            return Ok(resolver);
        }
        let resolvers = value_resolvers(&self.resolvers)?;
        Ok(self
            .resolver
            .get_or_init(|| ArgumentResolver::new(resolvers, self.named.clone())))
    }
}

impl ArgumentResolverInterface for LazyArgumentResolver {
    fn get_arguments(&self, input: &Input, command: &Function) -> ConsoleResult<Vec<Value>> {
        self.resolver()?.get_arguments(input, command)
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors as fallible"
)]
fn argument_resolver(arguments: &PhpArray) -> Result<Value> {
    let named = arc_of::<ServiceLocator>(&argument(arguments, 1, "namedResolvers"))
        .map(|locator| Arc::new(LocatorResolvers(locator)) as Arc<dyn NamedResolvers>);
    let resolver = LazyArgumentResolver {
        resolvers: argument(arguments, 0, "argumentValueResolvers"),
        named,
        resolver: OnceLock::new(),
    };
    Ok(Value::new_object(ArgumentResolverObject(Arc::new(
        resolver,
    ))))
}

fn service_value_resolver(arguments: &PhpArray) -> Result<Value> {
    let container = argument(arguments, 0, "container");
    let locator = arc_of::<ServiceLocator>(&container).ok_or_else(|| {
        type_error(
            ServiceValueResolver::CLASS,
            0,
            "container",
            "Psr\\Container\\ContainerInterface",
            &container,
        )
    })?;
    Ok(ValueResolverObject::value(ServiceValueResolver::new(
        locator,
    )))
}

/// `new MapInputValueResolver($builtinTypeResolver, $backedEnumResolver,
/// $dateTimeResolver, $validator)`: `validator_of` gives the validator
/// a `validator` service is (symfony/validator depends on console, so the
/// kernel that has both passes it).
///
/// # Errors
///
/// A `TypeError` for an argument that is not a value resolver, or a
/// validator `validator_of` does not know.
pub fn map_input_value_resolver(
    arguments: &PhpArray,
    validator_of: impl Fn(&Value) -> Option<Arc<dyn InputValidator>>,
) -> Result<Value> {
    let optional_resolver_at = |position: i64, name: &str| {
        let value = argument(arguments, position, name);
        if value.is_null() {
            return Ok(None);
        }
        ValueResolverObject::of(&value).map(Some).ok_or_else(|| {
            type_error(
                MapInputValueResolver::CLASS,
                position,
                name,
                &format!("?{VALUE_RESOLVER_INTERFACE}"),
                &value,
            )
        })
    };
    let resolver_at = |position: i64, name: &str| {
        let value = argument(arguments, position, name);
        ValueResolverObject::of(&value).ok_or_else(|| {
            type_error(
                MapInputValueResolver::CLASS,
                position,
                name,
                VALUE_RESOLVER_INTERFACE,
                &value,
            )
        })
    };
    let builtin_type_resolver = resolver_at(0, "builtinTypeResolver")?;
    let backed_enum_resolver = resolver_at(1, "backedEnumResolver")?;
    let date_time_resolver = resolver_at(2, "dateTimeResolver")?;
    let validator = argument(arguments, 3, "validator");
    let validator = if validator.is_null() {
        None
    } else {
        Some(validator_of(&validator).ok_or_else(|| {
            type_error(
                MapInputValueResolver::CLASS,
                3,
                "validator",
                "?Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
                &validator,
            )
        })?)
    };
    // `new UidValueResolver()` when the argument is not given
    UidValueResolver::register();
    let resolver = MapInputValueResolver::new(
        builtin_type_resolver,
        backed_enum_resolver,
        date_time_resolver,
        validator,
    )
    .with_input_file_resolver(optional_resolver_at(4, "inputFileResolver")?)
    .with_uid_resolver(optional_resolver_at(5, "uidResolver")?);
    Ok(ValueResolverObject::value(resolver))
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |c| (*c).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares the constructors of `console.argument_resolver` and its value
/// resolvers to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    UidValueResolver::register();
    if registry.class(VALUE_RESOLVER_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(VALUE_RESOLVER_INTERFACE));
    }
    if registry.class(ARGUMENT_RESOLVER_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(ARGUMENT_RESOLVER_INTERFACE));
    }
    let resolver = &[VALUE_RESOLVER_INTERFACE];
    add(
        registry,
        ARGUMENT_RESOLVER,
        &[ARGUMENT_RESOLVER_INTERFACE],
        argument_resolver,
    );
    add(registry, BackedEnumValueResolver::CLASS, resolver, |_| {
        Ok(ValueResolverObject::value(BackedEnumValueResolver))
    });
    add(registry, BuiltinTypeValueResolver::CLASS, resolver, |_| {
        Ok(ValueResolverObject::value(BuiltinTypeValueResolver))
    });
    add(
        registry,
        DateTimeValueResolver::CLASS,
        resolver,
        |arguments| {
            let clock = ValueClock::of(&argument(arguments, 0, "clock"))
                .map(|clock| Arc::new(clock) as ResolverClock);
            Ok(ValueResolverObject::value(DateTimeValueResolver::new(
                clock,
            )))
        },
    );
    add(
        registry,
        ServiceValueResolver::CLASS,
        resolver,
        service_value_resolver,
    );
    add(registry, DefaultValueResolver::CLASS, resolver, |_| {
        Ok(ValueResolverObject::value(DefaultValueResolver))
    });
    add(registry, VariadicValueResolver::CLASS, resolver, |_| {
        Ok(ValueResolverObject::value(VariadicValueResolver))
    });
    add(registry, MAP_INPUT_VALUE_RESOLVER, resolver, |arguments| {
        map_input_value_resolver(arguments, |_| None)
    });
    add(registry, INPUT_FILE_VALUE_RESOLVER, resolver, |_| {
        Ok(ValueResolverObject::value(InputFileValueResolver))
    });
    add(registry, UID_VALUE_RESOLVER, resolver, |_| {
        Ok(ValueResolverObject::value(UidValueResolver))
    });
}

/// The stopwatch a `debug.stopwatch` service value holds.
pub type StopwatchOf = fn(&Value) -> Option<Arc<Stopwatch>>;

/// The stopwatch argument at `position` of a traceable resolver.
fn stopwatch_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    stopwatch_of: StopwatchOf,
) -> Result<Arc<Stopwatch>> {
    let stopwatch = argument(arguments, position, "stopwatch");
    stopwatch_of(&stopwatch).ok_or_else(|| {
        type_error(
            class,
            position,
            "stopwatch",
            "Symfony\\Component\\Stopwatch\\Stopwatch",
            &stopwatch,
        )
    })
}

/// Declares the constructors of `TraceableArgumentResolver`
/// (`debug.console.argument_resolver`) and `TraceableValueResolver` to
/// `registry`. The stopwatch service is the http-kernel's, so the caller
/// says how to read it.
pub fn register_traceable_resolvers(registry: &mut ClassRegistry, stopwatch_of: StopwatchOf) {
    add(
        registry,
        TraceableArgumentResolver::CLASS,
        &[ARGUMENT_RESOLVER_INTERFACE],
        move |arguments| {
            let class = TraceableArgumentResolver::CLASS;
            let inner = argument(arguments, 0, "argumentResolver");
            let inner = initialize_lazy_object(&inner)?;
            let resolver = ArgumentResolverObject::of(&inner).ok_or_else(|| {
                type_error(
                    class,
                    0,
                    "argumentResolver",
                    ARGUMENT_RESOLVER_INTERFACE,
                    &inner,
                )
            })?;
            let stopwatch = stopwatch_argument(arguments, class, 1, stopwatch_of)?;
            Ok(Value::new_object(ArgumentResolverObject(Arc::new(
                TraceableArgumentResolver::new(resolver, stopwatch),
            ))))
        },
    );
    add(
        registry,
        TraceableValueResolver::CLASS,
        &[VALUE_RESOLVER_INTERFACE],
        move |arguments| {
            let class = TraceableValueResolver::CLASS;
            let inner = argument(arguments, 0, "inner");
            let inner = initialize_lazy_object(&inner)?;
            let resolver = ValueResolverObject::of(&inner)
                .ok_or_else(|| type_error(class, 0, "inner", VALUE_RESOLVER_INTERFACE, &inner))?;
            let stopwatch = stopwatch_argument(arguments, class, 1, stopwatch_of)?;
            Ok(ValueResolverObject::value(TraceableValueResolver::new(
                resolver, stopwatch,
            )))
        },
    );
}
