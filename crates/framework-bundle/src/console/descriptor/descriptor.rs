//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\Descriptor.php:
//! the dispatch on the described object, and the helpers the formats
//! share.
//!
//! Routes, route collections, the container, its parameters, env vars,
//! definitions, aliases, event dispatchers and callables are ported. A
//! callable is described from a PHP value or an event listener, through
//! [`CallableDescription`]: what each format reads of it (`is_array()`,
//! `is_string()`, a `\Closure`'s reflection, `method_exists($callable,
//! '__invoke')`).
//!
//! PHP reflection is the class registry of the container
//! (`getReflectionClass()`), or, for a definition described alone, the
//! registry of the build being run ([`current_class_registry`]).
//!
//! A PHP subclass of `Route` gives its own class name and `compile()`.
//! A Rust `Route` has no subclass, so the options carry a
//! [`RouteSubclass`] for the routes being described.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/Descriptor.php

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassRegistry, current_class_registry};
use symfony_dependency_injection::compiler::{
    AS_TAGGED_ITEM, AnalyzeServiceReferencesPass, CompilerPassInterface, attribute_argument,
    class_attributes,
};
use symfony_dependency_injection::container_builder::{ContainerBuilder, EnvFormat};
use symfony_dependency_injection::parameter_bag::{ParameterBag, ParameterDeprecation};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{Alias, Definition, InvalidBehavior};
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_http_kernel::controller_resolver::ClosureObject;
use symfony_routing::compiled_route::CompiledRoute;
use symfony_routing::route::{self, Route};
use symfony_routing::route_collection::RouteCollection;

/// What a descriptor describes.
pub enum Describable<'a> {
    /// `RouteCollection`.
    RouteCollection(&'a RouteCollection),
    /// `Route`.
    Route(&'a Route),
    /// `ParameterBag`.
    ParameterBag(&'a ParameterBag),
    /// `ContainerBuilder`: the options say what of it.
    ContainerBuilder(&'a mut ContainerBuilder),
    /// `ContainerBuilder`, as a kernel shares it: locked only while it is
    /// read, as its env vars (`env-vars`) are read one by one.
    SharedContainerBuilder(&'a Mutex<ContainerBuilder>),
    /// `Definition`.
    Definition(&'a Definition),
    /// `Alias`.
    Alias(&'a Alias),
    /// `EventDispatcherInterface`.
    EventDispatcher(&'a dyn EventDispatcherInterface),
    /// A callable.
    Callable(&'a Value),
}

/// A callable, as the descriptors read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallableDescription {
    /// `[$object, 'method']`: the object's class and the method.
    ObjectMethod { class: String, method: String },
    /// `['Class', 'method']` (the method may be `parent::method`).
    StaticMethod { class: String, method: String },
    /// `'function'` or `'Class::method'`.
    String(String),
    /// A `\Closure`: its name and `getClosureCalledClass()` (`None` when
    /// anonymous), and whether `getClosureThis()` is set.
    Closure {
        name: Option<String>,
        called_class: Option<String>,
        has_this: bool,
    },
    /// An object with `__invoke()`: its class.
    Invokable(String),
}

impl CallableDescription {
    /// A callable value; `InvalidArgumentException` (`Callable is not
    /// describable.`) for any other value.
    pub fn from_value(callable: &Value) -> Result<Self> {
        match callable {
            Value::Array(array) => {
                let mut values = array.values();
                let target = values.next().cloned().unwrap_or(Value::Null);
                let method = values.next().map_or_else(String::new, string);
                Ok(match target {
                    Value::Object(object) => Self::ObjectMethod {
                        class: object.class().to_owned(),
                        method,
                    },
                    other => Self::StaticMethod {
                        class: string(&other),
                        method,
                    },
                })
            }
            Value::String(s) => Ok(Self::String(s.to_string_lossy().into_owned())),
            Value::Object(object) if object.class().eq_ignore_ascii_case("Closure") => {
                let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
                let Ok(closure) = any.downcast::<ClosureObject>() else {
                    return Ok(Self::Closure {
                        name: None,
                        called_class: None,
                        has_this: false,
                    });
                };
                if closure.is_anonymous() {
                    return Ok(Self::Closure {
                        name: None,
                        called_class: None,
                        has_this: false,
                    });
                }
                Ok(Self::Closure {
                    name: Some(closure.name().to_owned()),
                    called_class: closure.called_class().map(ToOwned::to_owned),
                    has_this: closure.closure_this().is_some(),
                })
            }
            Value::Object(object)
                if object
                    .methods()
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case("__invoke")) =>
            {
                Ok(Self::Invokable(object.class().to_owned()))
            }
            _ => Err(ConsoleError::Thrown(Thrown::new(
                "InvalidArgumentException",
                "Callable is not describable.",
                0,
            ))),
        }
    }

    /// An event listener. A closure made from a method
    /// (`$object->method(...)`) is named by the method and the object's
    /// class; any other closure is anonymous.
    pub fn from_listener(listener: &Listener) -> Self {
        match listener {
            Listener::Closure(closure) => match closure.bound_method() {
                Some((class, method)) => Self::Closure {
                    name: Some(method.to_owned()),
                    called_class: Some(class.to_owned()),
                    has_this: true,
                },
                None => Self::Closure {
                    name: None,
                    called_class: None,
                    has_this: false,
                },
            },
            Listener::Function(name, _) => Self::String((*name).to_owned()),
            Listener::Method(object, method) => Self::ObjectMethod {
                class: object.class().to_owned(),
                method: (*method).to_owned(),
            },
            Listener::Lazy(factory, method) => Self::ObjectMethod {
                class: factory.name().unwrap_or("Closure").to_owned(),
                method: (*method).to_owned(),
            },
            Listener::Invokable(object) => Self::Invokable(object.class().to_owned()),
        }
    }
}

/// The listeners `describeEventDispatcherListeners()` lists without an
/// `event` option: those of the `events` option, or all of them, sorted
/// by event name (`ksort()`).
pub fn registered_listeners(
    dispatcher: &dyn EventDispatcherInterface,
    options: &DescribeOptions<'_>,
) -> Vec<(String, Vec<Listener>)> {
    let mut listeners = match options.events {
        Some(events) => events
            .iter()
            .map(|event| ((*event).to_owned(), dispatcher.get_listeners(event)))
            .collect(),
        None => dispatcher.get_all_listeners(),
    };
    listeners.sort_by(|(a, _), (b, _)| {
        compare(
            &key_value(&Key::from(a.as_str())),
            &key_value(&Key::from(b.as_str())),
        )
    });
    listeners
}

/// A subclass of `Route`: its class name and its `compile()`.
pub trait RouteSubclass {
    /// `$route::class`.
    fn class(&self) -> &str;

    /// `$route->compile()`.
    fn compile(&self, route: &Route) -> Result<CompiledRoute>;
}

/// `$container`: the closure that builds the debug container.
pub type ContainerGetter<'a> = &'a dyn Fn() -> Option<Arc<ContainerBuilder>>;

/// The `$options` of `describe()`.
#[derive(Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's options array, with its flags"
)]
pub struct DescribeOptions<'a> {
    /// `format` (the helper's; `txt` by default).
    pub format: &'a str,
    /// `raw_text`.
    pub raw_text: bool,
    /// `raw_output`, when set.
    pub raw_output: Option<bool>,
    /// `name`.
    pub name: Option<&'a str>,
    /// `show_controllers`.
    pub show_controllers: bool,
    /// `show_aliases`.
    pub show_aliases: bool,
    /// `method` (`''` or `null` is no filter).
    pub method: &'a str,
    /// `sort`.
    pub sort: Option<&'a str>,
    /// `container`.
    pub container: Option<ContainerGetter<'a>>,
    /// `json_encoding`.
    pub json_encoding: i64,
    /// The class of the described routes, when not `Route`.
    pub route_subclass: Option<&'a dyn RouteSubclass>,
    /// `show_hidden`.
    pub show_hidden: bool,
    /// `tag`.
    pub tag: Option<&'a str>,
    /// `group_by`.
    pub group_by: Option<&'a str>,
    /// `id`.
    pub id: Option<&'a str>,
    /// `parameter`.
    pub parameter: Option<&'a str>,
    /// `deprecations`.
    pub deprecations: bool,
    /// `omit_tags`.
    pub omit_tags: bool,
    /// `filter`: keeps the service ids for which it is true.
    pub filter: Option<&'a dyn Fn(&str) -> bool>,
    /// `is_debug`.
    pub is_debug: bool,
    /// `env-vars`.
    pub env_vars: bool,
    /// `event`.
    pub event: Option<&'a str>,
    /// `events`.
    pub events: Option<&'a [&'a str]>,
    /// `dispatcher_service_name`.
    pub dispatcher_service_name: Option<&'a str>,
}

/// An env var of `getContainerEnvVars()`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's env var array, with its flags"
)]
pub struct ContainerEnvVar {
    /// `name`.
    pub name: String,
    /// `processor`.
    pub processor: String,
    /// `default_available`.
    pub default_available: bool,
    /// `default_value`.
    pub default_value: Value,
    /// `runtime_available`.
    pub runtime_available: bool,
    /// `runtime_value`.
    pub runtime_value: Value,
    /// `processed_value`.
    pub processed_value: Value,
    /// `used`: whether the container or Symfony itself reads it.
    pub used: bool,
    /// `inlined`: whether it was read when the container was compiled.
    pub inlined: bool,
}

/// The names of the env vars that the container uses.
const ENV_VARS: &str = ".debug.container.env_vars";
/// The names of those that were read when it was compiled.
const INLINED_ENV_VARS: &str = ".debug.container.inlined_env_vars";

/// The output a descriptor writes to, and the `output` option.
pub enum DescriptorOutput<'o, 's> {
    /// An output, without the `output` option.
    Output(&'o mut dyn OutputInterface),
    /// An output, and the `output` option: a `SymfonyStyle` over it.
    WithStyle(&'o mut SymfonyStyle<'s>),
    /// A `SymfonyStyle`, which is also the `output` option (a command
    /// passes its `$io` as both).
    Style(&'o mut SymfonyStyle<'s>),
}

impl<'s> DescriptorOutput<'_, 's> {
    /// `$this->getOutput()`.
    pub fn output(&mut self) -> &mut dyn OutputInterface {
        match self {
            Self::Output(output) => &mut **output,
            Self::WithStyle(io) => io.output(),
            Self::Style(io) => &mut **io,
        }
    }

    /// `$options['output']`, when set.
    pub fn style(&mut self) -> Option<&mut SymfonyStyle<'s>> {
        match self {
            Self::Output(_) => None,
            Self::WithStyle(io) | Self::Style(io) => Some(&mut **io),
        }
    }

    /// `write($content, $decorated)`.
    pub fn write(&mut self, content: &str, decorated: bool) -> Result<()> {
        self.output().write_messages(
            &[content],
            false,
            if decorated { OUTPUT_NORMAL } else { OUTPUT_RAW },
        )
    }
}

/// `abstract class Descriptor`: what each format describes.
pub trait Descriptor {
    /// `describeRouteCollection($routes, $options)`.
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeRoute($route, $options)`.
    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeContainerParameters($parameters, $options)`.
    fn describe_container_parameters(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameters: &ParameterBag,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeContainerTags($container, $options)`.
    fn describe_container_tags(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeContainerService($service, $options, $container)`.
    fn describe_container_service(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        service: &Service,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()>;

    /// `describeContainerServices($container, $options)`.
    fn describe_container_services(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeContainerDeprecations($container, $options)`.
    fn describe_container_deprecations(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeContainerDefinition($definition, $options, $container)`.
    fn describe_container_definition(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        definition: &Definition,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()>;

    /// `describeContainerAlias($alias, $options, $container)`.
    fn describe_container_alias(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        alias: &Alias,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()>;

    /// `describeContainerParameter($parameter, $deprecation, $options)`.
    fn describe_container_parameter(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameter: &Value,
        deprecation: Option<&ParameterDeprecationText>,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeContainerEnvVars($envs, $options)`.
    fn describe_container_env_vars(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        envs: &[ContainerEnvVar],
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeEventDispatcherListeners($eventDispatcher, $options)`.
    fn describe_event_dispatcher_listeners(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        dispatcher: &dyn EventDispatcherInterface,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeCallable($callable, $options)`.
    fn describe_callable(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        callable: &CallableDescription,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;
}

/// `describe($output, $object, $options)`.
pub fn describe<D: Descriptor + ?Sized>(
    descriptor: &mut D,
    output: &mut DescriptorOutput<'_, '_>,
    object: Describable<'_>,
    options: &DescribeOptions<'_>,
) -> Result<()> {
    match object {
        Describable::RouteCollection(routes) => {
            let routes = sort_route_collection(
                filter_routes_by_http_method(routes, options.method),
                options.sort,
            )?;
            descriptor.describe_route_collection(output, &routes, options)
        }
        Describable::Route(route) => descriptor.describe_route(output, route, options),
        Describable::ParameterBag(parameters) => {
            descriptor.describe_container_parameters(output, parameters, options)
        }
        Describable::Definition(definition) => {
            descriptor.describe_container_definition(output, definition, options, None)
        }
        Describable::Alias(alias) => {
            descriptor.describe_container_alias(output, alias, options, None)
        }
        Describable::EventDispatcher(dispatcher) => {
            descriptor.describe_event_dispatcher_listeners(output, dispatcher, options)
        }
        Describable::Callable(callable) => {
            let callable = CallableDescription::from_value(callable)?;
            descriptor.describe_callable(output, &callable, options)
        }
        Describable::SharedContainerBuilder(container) if options.env_vars => {
            let envs = get_container_env_vars(container)?;
            descriptor.describe_container_env_vars(output, &envs, options)
        }
        Describable::SharedContainerBuilder(container) => {
            let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
            describe(
                descriptor,
                output,
                Describable::ContainerBuilder(&mut container),
                options,
            )
        }
        Describable::ContainerBuilder(container) => {
            AnalyzeServiceReferencesPass::new(false, false)
                .process(container)
                .map_err(|e| di_error(&e))?;

            let result = describe_container(descriptor, output, container, options);

            container
                .get_compiler()
                .get_service_reference_graph_mut()
                .clear();
            result
        }
    }
}

/// The env vars that Symfony reads itself, outside the container, and that
/// apps set in their .env files.
const ENV_VARS_READ_OUTSIDE_THE_CONTAINER: [&str; 15] = [
    // the runtime and the kernel
    "APP_ENV",
    "APP_DEBUG",
    "APP_RUNTIME",
    "APP_RUNTIME_OPTIONS",
    "APP_CACHE_DIR",
    "APP_BUILD_DIR",
    "APP_SHARE_DIR",
    "APP_LOG_DIR",
    // the console, the error handler and the dumper
    "SHELL_VERBOSITY",
    "SYMFONY_IDE",
    "VAR_DUMPER_FORMAT",
    "VAR_DUMPER_SERVER",
    // the tests
    "KERNEL_CLASS",
    "SYMFONY_DEPRECATIONS_HELPER",
    "SYMFONY_HTTP_RECORDER",
];

/// `getParameter($name)`, a list of strings; empty without the parameter.
fn list_parameter(container: &Mutex<ContainerBuilder>, name: &str) -> Result<Vec<String>> {
    let builder = container.lock().unwrap_or_else(PoisonError::into_inner);
    if !builder.has_parameter(name) {
        return Ok(Vec::new());
    }
    let list = builder.get_parameter(name).map_err(|e| di_error(&e))?;
    Ok(list
        .as_array()
        .map_or_default(|list| list.values().map(string).collect()))
}

/// `getContainerEnvVars($container)`: the env vars the container uses
/// (`.debug.container.env_vars`) and those the .env files declare, with
/// their default, run-time and processed values.
pub fn get_container_env_vars(container: &Mutex<ContainerBuilder>) -> Result<Vec<ContainerEnvVar>> {
    if !container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .has_parameter(ENV_VARS)
    {
        return Ok(Vec::new());
    }

    // a chain ending on the separator, as in "not:default:kernel.runtime_mode.web:", reads a
    // container parameter rather than the environment, so it has no name to report
    let mut found = list_parameter(container, ENV_VARS)?;
    found.retain(|env| !split_env_name(env).0.is_empty());

    let mut used: BTreeSet<String> = found
        .iter()
        .map(|env| split_env_name(env).0.to_owned())
        .collect();

    // variables declared in .env that the container never references: they are the point of
    // the listing, and the compiler knows nothing about them
    found.extend(
        get_dotenv_vars()
            .into_iter()
            .filter(|name| !used.contains(name)),
    );

    used.extend(ENV_VARS_READ_OUTSIDE_THE_CONTAINER.map(str::to_owned));

    let inlined = list_parameter(container, INLINED_ENV_VARS)?;

    let mut envs = BTreeMap::new();
    for env in found {
        let (name, processor) = split_env_name(&env);
        let (name, processor) = (name.to_owned(), processor.to_owned());
        let (has_default, default_value) = {
            let builder = container.lock().unwrap_or_else(PoisonError::into_inner);
            let parameter = format!("env({name})");
            if builder.has_parameter(&parameter) {
                let value = builder
                    .get_parameter_bag()
                    .parent_get(&parameter)
                    .map_err(|e| di_error(&e))?;
                (true, value)
            } else {
                (false, Value::Null)
            }
        };
        // $_ENV[$name] ?? $_SERVER[$name] ?? getenv($name)
        let runtime_value = symfony_console::env::env(&name)
            .or_else(|| symfony_console::env::server(&name))
            .or_else(|| symfony_console::env::getenv(&name))
            .map_or(Value::Null, Value::from);
        let has_runtime = !runtime_value.is_null();
        let processed_value = if has_runtime || has_default {
            // `getEnv()` through the builder's env var resolver: a
            // kernel's reads the kernel's `$_ENV`, `$_SERVER` and
            // `getenv()`.
            container
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_env(&env)
                .map_err(|e| di_error(&e))?
        } else {
            Value::Null
        };
        let is_used = used.contains(&name);
        let is_inlined = inlined.contains(&env);
        envs.insert(
            format!("{name}{processor}"),
            ContainerEnvVar {
                name,
                processor,
                default_available: has_default,
                default_value,
                runtime_available: has_runtime,
                runtime_value,
                processed_value,
                used: is_used,
                inlined: is_inlined,
            },
        );
    }

    Ok(envs.into_values().collect())
}

/// `splitEnvName($env)`: the variable name and the processor chain applied
/// to it.
fn split_env_name(env: &str) -> (&str, &str) {
    env.rsplit_once(':')
        .map_or((env, "string"), |(processor, name)| (name, processor))
}

/// `getDotenvVars()`: the variables that the .env files declare.
fn get_dotenv_vars() -> Vec<String> {
    symfony_console::env::server("SYMFONY_DOTENV_VARS")
        .or_else(|| symfony_console::env::env("SYMFONY_DOTENV_VARS"))
        .map_or_default(|names| {
            names
                .split(',')
                .filter(|name| !name.is_empty() && *name != "0")
                .map(str::to_owned)
                .collect()
        })
}

/// `describe()` of a `ContainerBuilder`.
fn describe_container<D: Descriptor + ?Sized>(
    descriptor: &mut D,
    output: &mut DescriptorOutput<'_, '_>,
    container: &mut ContainerBuilder,
    options: &DescribeOptions<'_>,
) -> Result<()> {
    let deprecated_parameters = if options.parameter.is_some() {
        all_deprecated(container.get_parameter_bag())
    } else {
        Vec::new()
    };

    if options.group_by == Some("tags") {
        return descriptor.describe_container_tags(output, container, options);
    }
    if let Some(id) = options.id {
        let service = resolve_service_definition(container, id)?;
        return descriptor.describe_container_service(output, &service, options, Some(container));
    }
    if let Some(parameter) = options.parameter {
        let value = container
            .get_parameter(parameter)
            .map_err(|e| di_error(&e))?;
        let value = container
            .resolve_env_placeholders(value, &EnvFormat::Placeholder, None)
            .map_err(|e| di_error(&e))?;
        return descriptor.describe_container_parameter(
            output,
            &value,
            deprecation_of(&deprecated_parameters, parameter),
            options,
        );
    }
    if options.deprecations {
        return descriptor.describe_container_deprecations(output, container, options);
    }
    descriptor.describe_container_services(output, container, options)
}

/// `$route::class`.
pub fn route_class<'a>(options: &DescribeOptions<'a>) -> &'a str {
    options
        .route_subclass
        .map_or(route::CLASS, |subclass| subclass.class())
}

/// `$route->compile()`.
pub fn compile(route: &Route, options: &DescribeOptions<'_>) -> Result<CompiledRoute> {
    if let Some(subclass) = options.route_subclass {
        return subclass.compile(route);
    }
    let mut route = route.clone();
    route.compile().cloned().map_err(|e| {
        ConsoleError::Thrown(Thrown::new(
            e.class().name(),
            e.message().to_string_lossy().into_owned(),
            0,
        ))
    })
}

/// `$route->getMethods()` or `getSchemes()` as strings.
pub fn strings(array: &PhpArray) -> Vec<String> {
    array.values().map(string).collect()
}

/// `(string) $value` of a string.
pub fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `formatValue($value)`.
pub fn format_value(value: &Value) -> String {
    if let Value::Object(object) = value {
        if object.instance_of("UnitEnum") {
            // ltrim(var_export($value, true), '\\')
            let name = object
                .properties()
                .get(&Key::from("name"))
                .map_or_default(string);
            return format!("{}::{name}", object.class().trim_start_matches('\\'));
        }
        return format!("object({})", object.class());
    }
    if let Value::String(s) = value {
        return s.to_string_lossy().into_owned();
    }

    // preg_replace("/\n\s*/s", '', var_export($value, true))
    let exported = symfony_console::php::var_export(value);
    let mut out = String::with_capacity(exported.len());
    let mut chars = exported.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            while chars
                .peek()
                .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'))
            {
                chars.next();
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `ksort($array)`: the entries by key, as PHP 8 compares them.
pub fn ksort(array: &PhpArray) -> Vec<(Key, Value)> {
    let mut entries: Vec<(Key, Value)> =
        array.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    entries.sort_by(|(a, _), (b, _)| compare(&key_value(a), &key_value(b)));
    entries
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// A key as a string.
pub fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `getReverseAliases($routes)`: for each route, the aliases of it.
pub fn get_reverse_aliases(routes: &RouteCollection) -> Vec<(String, Vec<String>)> {
    let mut reverse: Vec<(String, Vec<String>)> = Vec::new();
    for (name, alias) in routes.aliases() {
        let id = alias.id().to_string_lossy().into_owned();
        let name = name.to_string_lossy().into_owned();
        match reverse.iter_mut().find(|(k, _)| *k == id) {
            Some((_, names)) => names.push(name),
            None => reverse.push((id, vec![name])),
        }
    }
    reverse
}

/// The aliases of the route `name`.
pub fn aliases_of<'a>(reverse: &'a [(String, Vec<String>)], name: &str) -> &'a [String] {
    reverse
        .iter()
        .find(|(id, _)| id == name)
        .map_or(&[], |(_, names)| names.as_slice())
}

/// `filterRoutesByHttpMethod($routes, $method)`.
fn filter_routes_by_http_method(routes: &RouteCollection, method: &str) -> RouteCollection {
    let mut filtered = routes.clone();
    // `!$method`: '' and '0'
    if method.is_empty() || method == "0" {
        return filtered;
    }
    let removed: Vec<Vec<u8>> = routes
        .all()
        .into_iter()
        .filter(|(_, route)| {
            !route.methods().is_empty() && !strings(route.methods()).iter().any(|m| m == method)
        })
        .map(|(name, _)| name.as_bytes().to_vec())
        .collect();
    for name in removed {
        filtered.remove(&name);
    }
    filtered
}

/// A sort column's value of a route: its name, the route, and how
/// methods and schemes are joined.
type SortValue = fn(&str, &Route, &dyn Fn(&PhpArray) -> String) -> String;

/// `sortRouteCollection($routes, $sort)`.
fn sort_route_collection(routes: RouteCollection, sort: Option<&str>) -> Result<RouteCollection> {
    let Some(sort) = sort else {
        return Ok(routes);
    };

    let sort = sort.to_ascii_lowercase();
    let joined = |array: &PhpArray| strings(array).join("|").to_ascii_lowercase();
    let get_sort_value: SortValue = match sort.as_str() {
        "name" => |name, _, _| name.to_ascii_lowercase(),
        "path" => |_, route, _| route.path().to_string_lossy().to_ascii_lowercase(),
        "method" => |_, route, joined| joined(route.methods()),
        "scheme" => |_, route, joined| joined(route.schemes()),
        "host" => |_, route, _| route.host().to_string_lossy().to_ascii_lowercase(),
        _ => {
            return Err(invalid_argument(format!(
                "The sort column \"{sort}\" is not supported."
            )));
        }
    };

    let mut sort_values: Vec<(String, Value)> = routes
        .all()
        .into_iter()
        .map(|(name, route)| {
            let name = name.to_string_lossy().into_owned();
            let value = get_sort_value(&name, route, &joined);
            (name, Value::from(value.as_str()))
        })
        .collect();
    // asort(): stable, values compared as PHP does
    sort_values.sort_by(|(_, a), (_, b)| compare(a, b));

    let mut sorted = RouteCollection::new();
    for (name, _) in &sort_values {
        if let Ok(Some(route)) = routes.get(name.as_bytes()) {
            sorted.add(name.as_str(), route.clone(), 0);
        }
    }

    for (alias_name, alias) in routes.aliases() {
        let new_alias = sorted
            .add_alias(alias_name.as_bytes(), alias.id().as_bytes())
            .map_err(|e| routing_error(&e))?;
        if alias.is_deprecated()
            && let Some(deprecation) = alias.deprecation(alias_name.as_bytes())
        {
            let message = deprecation
                .message
                .to_string_lossy()
                .replace(alias_name.to_string_lossy().as_ref(), "%alias_id%");
            new_alias
                .set_deprecated(deprecation.package, deprecation.version, message)
                .map_err(|e| routing_error(&e))?;
        }
    }

    Ok(sorted)
}

/// A routing exception as PHP throws it.
fn routing_error(error: &symfony_routing::exception::Error) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        0,
    ))
}

/// PHP's `\InvalidArgumentException`.
pub fn invalid_argument(message: String) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new("InvalidArgumentException", message, 0))
}

// The container part of `Descriptor`.

/// `ContainerInterface::class`.
pub const CONTAINER_INTERFACE: &str = "Symfony\\Component\\DependencyInjection\\ContainerInterface";

/// What `resolveServiceDefinition()` gives: a definition, an alias, or
/// the service itself (one set on the container, without a definition).
#[derive(Debug, Clone)]
pub enum Service {
    Definition(Definition),
    Alias(Alias),
    Object(Value),
}

/// `$service::class` of a service that is neither a definition nor an
/// alias.
pub fn object_class(value: &Value) -> String {
    match value {
        Value::Object(object) => object.class().to_owned(),
        other => other.debug_type(),
    }
}

/// A deprecation as `allDeprecated()` gives it: package, version and the
/// `sprintf()` of the message with its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterDeprecationText {
    pub package: String,
    pub version: String,
    pub message: String,
}

impl ParameterDeprecationText {
    /// `\sprintf(...\array_slice($deprecation, 2))`.
    pub fn of(deprecation: &ParameterDeprecation) -> Self {
        let mut args = deprecation.args.iter();
        let mut message = String::new();
        let mut chars = deprecation.message.chars();
        while let Some(c) = chars.next() {
            if c == '%' {
                match chars.next() {
                    Some('s') => message.push_str(&args.next().map_or_default(string)),
                    Some(other) if other != '%' => {
                        message.push('%');
                        message.push(other);
                    }
                    _ => message.push('%'),
                }
            } else {
                message.push(c);
            }
        }
        Self {
            package: deprecation.package.clone(),
            version: deprecation.version.clone(),
            message,
        }
    }

    /// `Since %s %s: %s`.
    pub fn since(&self) -> String {
        format!("Since {} {}: {}", self.package, self.version, self.message)
    }
}

/// `$parameters->allDeprecated()`, by parameter name.
pub fn all_deprecated(parameters: &ParameterBag) -> Vec<(String, ParameterDeprecationText)> {
    parameters
        .all_deprecated()
        .iter()
        .map(|(name, deprecation)| (name.clone(), ParameterDeprecationText::of(deprecation)))
        .collect()
}

/// The deprecation of `name` among `deprecated`.
pub fn deprecation_of<'a>(
    deprecated: &'a [(String, ParameterDeprecationText)],
    name: &str,
) -> Option<&'a ParameterDeprecationText> {
    deprecated.iter().find(|(n, _)| n == name).map(|(_, d)| d)
}

/// A container error as the exception PHP throws.
pub fn di_error(error: &symfony_dependency_injection::exception::Error) -> ConsoleError {
    crate::console::application::console_error(error)
}

/// `ltrim(var_export($value, true), '\\')` of each `\UnitEnum` in the
/// value, as `array_walk_recursive()` does.
pub fn enums_as_names(value: &Value) -> Value {
    match value {
        Value::Array(array) => {
            let mut walked = PhpArray::new();
            for (key, value) in array {
                walked.insert(key.clone(), enums_as_names(value));
            }
            Value::Array(walked)
        }
        Value::Object(object) if object.instance_of("UnitEnum") => {
            Value::from(format_value(value).as_str())
        }
        other => other.clone(),
    }
}

/// `formatParameter($value)`.
pub fn format_parameter(value: &Value) -> String {
    if let Value::Object(object) = value
        && object.instance_of("UnitEnum")
    {
        return format_value(value);
    }

    let value = enums_as_names(value);
    if matches!(value, Value::Bool(_) | Value::Array(_) | Value::Null) {
        let json = php2rs_compatibility_tools::value::json::encode(&value, 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        // preg_match('/^(.{60})./us', $jsonString, $matches)
        let mut chars = json.char_indices();
        if let Some((end, _)) = chars.nth(60) {
            return format!("{}...", &json[..end]);
        }
        return json;
    }

    string(&value)
}

/// `resolveServiceDefinition($container, $serviceId)`.
pub fn resolve_service_definition(
    container: &mut ContainerBuilder,
    service_id: &str,
) -> Result<Service> {
    if container.has_definition(service_id) {
        return container
            .get_definition(service_id)
            .map(Service::Definition)
            .map_err(|e| di_error(&e));
    }

    // Some service IDs don't have a Definition, they're aliases
    if container.has_alias(service_id) {
        return container
            .get_alias(service_id)
            .map(Service::Alias)
            .map_err(|e| di_error(&e));
    }

    if service_id == "service_container" {
        let definition = Definition::with_class(CONTAINER_INTERFACE);
        definition.set_public(true).set_synthetic(true);
        return Ok(Service::Definition(definition));
    }

    // the service has been injected in some special way, just return the service
    container
        .get(service_id, InvalidBehavior::Exception)
        .map(|service| Service::Object(service.unwrap_or(Value::Null)))
        .map_err(|e| di_error(&e))
}

/// `'.' === ($serviceId[0] ?? null)`.
pub fn is_hidden(service_id: &str) -> bool {
    service_id.starts_with('.')
}

/// The services with a tag, by id.
pub type TaggedServices = Vec<(String, Service)>;

/// `findDefinitionsByTag($container, $showHidden)`: for each tag, the
/// services with it.
pub fn find_definitions_by_tag(
    container: &mut ContainerBuilder,
    show_hidden: bool,
) -> Result<Vec<(String, TaggedServices)>> {
    let mut definitions: Vec<(String, TaggedServices)> = Vec::new();
    let tags = sort_strings(container.find_tags());

    for tag in tags {
        let ids: Vec<String> = container
            .find_tagged_service_ids(&tag, false)
            .map_err(|e| di_error(&e))?
            .keys()
            .map(ToString::to_string)
            .collect();
        for service_id in ids {
            let definition = resolve_service_definition(container, &service_id)?;

            if show_hidden ^ is_hidden(&service_id) {
                continue;
            }

            match definitions.iter_mut().find(|(t, _)| *t == tag) {
                Some((_, services)) => services.push((service_id, definition)),
                None => definitions.push((tag.clone(), vec![(service_id, definition)])),
            }
        }
    }

    Ok(definitions)
}

/// `asort()` of strings: by value, as PHP 8 compares them, keeping the
/// order of equal values.
pub fn sort_strings(mut values: Vec<String>) -> Vec<String> {
    values.sort_by(|a, b| compare(&Value::from(a.as_str()), &Value::from(b.as_str())));
    values
}

/// `sortParameters($parameters)`.
pub fn sort_parameters(parameters: &ParameterBag) -> Vec<(Key, Value)> {
    ksort(parameters.all())
}

/// `sortServiceIds($serviceIds)`.
pub fn sort_service_ids(service_ids: Vec<String>) -> Vec<String> {
    sort_strings(service_ids)
}

/// `$tag['priority'] ?? 0`.
fn priority_of(tag: &Value) -> Value {
    match tag {
        Value::Array(tag) => tag
            .get(&Key::from("priority"))
            .filter(|p| !p.is_null())
            .cloned()
            .unwrap_or(Value::Int(0)),
        _ => Value::Int(0),
    }
}

/// `sortTaggedServicesByPriority($services)`: the ids, by their highest
/// tag priority, highest first.
pub fn sort_tagged_services_by_priority(services: &[(String, PhpArray)]) -> Vec<String> {
    let mut max_priority: Vec<(String, Value)> = services
        .iter()
        .map(|(service, tags)| {
            let mut max = Value::Int(i64::MIN);
            for tag in tags.values() {
                let current = priority_of(tag);
                if compare(&max, &current) == Ordering::Less {
                    max = current;
                }
            }
            (service.clone(), max)
        })
        .collect();
    max_priority.sort_by(|(_, a), (_, b)| compare(b, a));
    max_priority
        .into_iter()
        .map(|(service, _)| service)
        .collect()
}

/// `sortTagsByPriority($tags)`.
pub fn sort_tags_by_priority(tags: &PhpArray) -> PhpArray {
    let mut sorted = PhpArray::new();
    for (tag_name, tag) in tags {
        let tag = match tag {
            Value::Array(tag) => sort_by_priority(tag),
            _ => PhpArray::new(),
        };
        sorted.insert(tag_name.clone(), Value::Array(tag));
    }
    sorted
}

/// `sortByPriority($tag)`: a list, highest priority first.
pub fn sort_by_priority(tag: &PhpArray) -> PhpArray {
    let mut entries: Vec<Value> = tag.values().cloned().collect();
    entries.sort_by(|a, b| compare(&priority_of(b), &priority_of(a)));
    PhpArray::list(entries)
}

/// `resolvePriorityServiceTags($container, $definition, $tagName)`: the
/// tags, where a tag has no priority given the class's default priority
/// (its static `getDefaultPriority()`, or its `#[AsTaggedItem]` when the
/// definition is autoconfigured).
pub fn resolve_priority_service_tags(
    container: &mut ContainerBuilder,
    definition: &Definition,
    tag_name: Option<&str>,
) -> Result<PhpArray> {
    let tags = match tag_name {
        Some(tag_name) => definition.tag(tag_name),
        None => definition.tags(),
    };

    let class = definition.class();
    let Some(r) = container
        .get_reflection_class(class.as_deref(), false)
        .map_err(|e| di_error(&e))?
    else {
        return Ok(tags);
    };

    let registry = container.class_registry();
    let mut priority: Option<Value> = None;
    if let Some((_, method)) = registry.find_method(&r, "getDefaultPriority") {
        if method.is_public() && method.is_static && !method.is_abstract {
            let default_priority = match &method.implementation {
                Some(implementation) => implementation
                    .call(&PhpArray::new())
                    .map_err(|e| di_error(&e))?,
                None => method.returns.clone().unwrap_or(Value::Null),
            };
            if let Value::Int(_) = default_priority {
                priority = Some(default_priority);
            }
        }
    } else if definition.is_autoconfigured() && !definition.has_tag("container.ignore_attributes") {
        priority = class_attributes(&r, AS_TAGGED_ITEM)
            .next()
            .map(|attribute| attribute_argument(attribute, 1, "priority").unwrap_or(Value::Null));
    }

    let Some(priority) = priority.filter(Value::is_truthy) else {
        return Ok(tags);
    };

    let with_priority = |tag: &Value| -> Value {
        let Value::Array(tag) = tag else {
            return tag.clone();
        };
        let mut tag = tag.clone();
        if tag.get(&Key::from("priority")).is_none_or(Value::is_null) {
            tag.insert("priority", priority.clone());
        }
        Value::Array(tag)
    };

    let mut resolved = PhpArray::new();
    if tag_name.is_some() {
        for (key, tag) in &tags {
            resolved.insert(key.clone(), with_priority(tag));
        }
    } else {
        for (name, configs) in &tags {
            let mut tag_configs = PhpArray::new();
            if let Value::Array(configs) = configs {
                for (key, tag) in configs {
                    tag_configs.insert(key.clone(), with_priority(tag));
                }
            }
            resolved.insert(name.clone(), Value::Array(tag_configs));
        }
    }
    Ok(resolved)
}

/// `getClassDescription($class)`: the first paragraph of the class's doc
/// comment, from the classes of `registry` (the container's, or the
/// classes of the build being run).
pub fn get_class_description(class: &str, registry: Option<&ClassRegistry>) -> String {
    let current = current_class_registry();
    let Some(registry) = registry.or(current.as_deref()) else {
        return String::new();
    };
    let Some(r) = registry.class(class) else {
        return String::new();
    };
    let Some(doc_comment) = r.doc_comment.as_deref().filter(|d| !d.is_empty()) else {
        return String::new();
    };

    // substr($docComment, 3, -2)
    let inner = doc_comment
        .get(3..doc_comment.len().saturating_sub(2))
        .unwrap_or_default();
    let inner = &replace_inline_tags(inner);
    // preg_split('#\n\s*\*\s*[\n@]#', ..., 2)[0]
    let first = split_paragraph(inner);

    if first.trim_start_matches(PHP_WHITESPACE).starts_with('@') {
        return String::new();
    }

    // trim(preg_replace('#\s*\n\s*\*\s*#', ' ', $docComment))
    join_lines(first).trim_matches(PHP_WHITESPACE).to_owned()
}

/// `{@see Target text}` and `{@link target text}` as their text, or their
/// target without a text: `preg_replace_callback(
/// '#\{@(?:see|link)\s++([^\s}]++)\s*+([^}]*)\}#', …)`.
fn replace_inline_tags(text: &str) -> String {
    let mut replaced = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{@") {
        replaced.push_str(&rest[..start]);
        let tag = &rest[start..];
        if let Some((replacement, length)) = inline_tag(tag) {
            replaced.push_str(replacement);
            rest = &tag[length..];
        } else {
            replaced.push_str("{@");
            rest = &tag[2..];
        }
    }
    replaced.push_str(rest);
    replaced
}

/// What replaces the inline tag at the start of `tag`, and the tag's
/// length.
fn inline_tag(tag: &str) -> Option<(&str, usize)> {
    let body = tag
        .strip_prefix("{@see")
        .or_else(|| tag.strip_prefix("{@link"))?;
    let end = body.find('}')?;
    let content = body[..end]
        .strip_prefix(is_pcre_space)?
        .trim_start_matches(is_pcre_space);
    let (target, text) = content
        .split_once(is_pcre_space)
        .map_or((content, ""), |(target, text)| {
            (target, text.trim_start_matches(is_pcre_space))
        });
    if target.is_empty() {
        return None;
    }
    let text = text.trim_end_matches(PHP_WHITESPACE);
    let replacement = if text.is_empty() || text == "0" {
        target
    } else {
        text
    };
    Some((replacement, tag.len() - body.len() + end + 1))
}

/// The characters `trim()` takes away.
const PHP_WHITESPACE: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

/// PCRE `\s`.
fn is_pcre_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

/// The text before the first `\n\s*\*\s*[\n@]`.
fn split_paragraph(text: &str) -> &str {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, &(start, c)) in chars.iter().enumerate() {
        if c != '\n' {
            continue;
        }
        // \s* then \* then \s* then [\n@], with backtracking over \s
        let mut j = i + 1;
        while j < chars.len() && is_pcre_space(chars[j].1) {
            j += 1;
        }
        // the greedy \s* may give back characters, but none of them is '*'
        if j >= chars.len() || chars[j].1 != '*' {
            continue;
        }
        let mut k = j + 1;
        let spaces_start = k;
        while k < chars.len() && is_pcre_space(chars[k].1) {
            k += 1;
        }
        if k < chars.len() && matches!(chars[k].1, '\n' | '@') {
            return &text[..start];
        }
        // backtrack \s*: a '\n' among the spaces ends the match there
        if chars[spaces_start..k].iter().any(|&(_, c)| c == '\n') {
            return &text[..start];
        }
    }
    text
}

/// `preg_replace('#\s*\n\s*\*\s*#', ' ', $text)`.
fn join_lines(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if is_pcre_space(chars[i]) {
            // a run of spaces that holds a '\n' followed by \s*\*\s*
            let mut j = i;
            while j < chars.len() && is_pcre_space(chars[j]) {
                j += 1;
            }
            if chars[i..j].contains(&'\n') && j < chars.len() && chars[j] == '*' {
                let mut k = j + 1;
                while k < chars.len() && is_pcre_space(chars[k]) {
                    k += 1;
                }
                out.push(' ');
                i = k;
                continue;
            }
            out.extend(&chars[i..j]);
            i = j;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `getServiceEdges($container, $serviceId)`: the ids of the services
/// that use it.
pub fn get_service_edges(container: &mut ContainerBuilder, service_id: &str) -> Vec<String> {
    let graph = container.get_compiler().get_service_reference_graph();
    let Ok(node) = graph.get_node(service_id) else {
        return Vec::new();
    };
    let mut edges: Vec<String> = Vec::new();
    for edge in graph.node(node).get_in_edges() {
        let source = graph.node(graph.edge(*edge).get_source_node()).get_id();
        if !edges.iter().any(|e| e == source) {
            edges.push(source.to_owned());
        }
    }
    edges
}

/// An entry of `getDecorationStack()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecorationStackItem {
    pub id: String,
    pub class: Option<String>,
    pub priority: i64,
}

/// `getDecorationStack($container, $id)`.
pub fn get_decoration_stack(container: &ContainerBuilder, id: &str) -> Vec<DecorationStackItem> {
    let mut stack = Vec::new();
    let mut id = id.to_owned();

    while container.has_definition(&id) || container.has_alias(&id) {
        // resolve Alias and continue
        if container.has_alias(&id) {
            match container.get_alias(&id) {
                Ok(alias) => id = alias.id(),
                Err(_) => break,
            }
            continue;
        }

        let Ok(definition) = container.get_definition(&id) else {
            break;
        };
        stack.push(DecorationStackItem {
            id: id.clone(),
            class: definition.class(),
            priority: definition.decoration_priority().unwrap_or(0),
        });

        match definition
            .inner_service_id()
            .filter(|i| !i.is_empty() && i != "0")
        {
            Some(next) => id = next,
            None => break,
        }
    }

    stack
}

/// The entries of the container's deprecation log
/// (`%kernel.build_dir%/%kernel.container_class%Deprecations.log`), or
/// `None` when the file does not exist.
pub fn deprecation_logs(container: &ContainerBuilder) -> Result<Option<Vec<PhpArray>>> {
    let build_dir = container
        .get_parameter("kernel.build_dir")
        .map_err(|e| di_error(&e))?;
    let container_class = container
        .get_parameter("kernel.container_class")
        .map_err(|e| di_error(&e))?;
    let path = format!(
        "{}/{}Deprecations.log",
        string(&build_dir),
        string(&container_class)
    );
    if !std::path::Path::new(&path).exists() {
        return Ok(None);
    }

    let data = std::fs::read(&path).map_err(|e| {
        ConsoleError::Thrown(Thrown::new(
            "ErrorException",
            format!("file_get_contents({path}): Failed to open stream: {e}"),
            0,
        ))
    })?;
    // unserialize(..., ['allowed_classes' => false])
    let logs = php2rs_compatibility_tools::value::serialize::unserialize(
        &data,
        &php2rs_compatibility_tools::value::serialize::Classes::new(),
        &php2rs_compatibility_tools::value::constants::Registry::default(),
    );
    Ok(Some(match logs {
        Some(Value::Array(logs)) => logs
            .values()
            .filter_map(|log| match log {
                Value::Array(log) => Some(log.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }))
}

/// `$log[$key]` of a deprecation log entry, as a string.
pub fn log_field(log: &PhpArray, key: &str) -> String {
    log.get(&Key::from(key)).map_or_default(string)
}

/// `$log['count']` of a deprecation log entry.
pub fn log_count(log: &PhpArray) -> i64 {
    match log.get(&Key::from("count")) {
        Some(Value::Int(count)) => *count,
        Some(other) => string(other).parse().unwrap_or(0),
        None => 0,
    }
}

/// The factory of a definition, as the descriptors show it.
#[derive(Debug, Clone)]
pub enum Factory {
    /// `[Reference, method]`.
    Service(String, String),
    /// `[Definition, method]`: the inline definition's class.
    InlineService(Option<String>, String),
    /// `[class, method]`.
    Class(String, String),
    /// A function name.
    Function(String),
}

/// `if ($factory = $definition->getFactory())`.
pub fn factory_of(definition: &Definition) -> Option<Factory> {
    let factory = definition.factory();
    if !factory.is_truthy() {
        return None;
    }
    if let Value::Array(factory) = &factory {
        let mut values = factory.values();
        let first = values.next().cloned().unwrap_or(Value::Null);
        let method = values.next().map_or_default(string);
        return Some(if let Some(reference) = Reference::from_value(&first) {
            Factory::Service(reference.id().to_owned(), method)
        } else if let Some(inline) = Definition::from_value(&first) {
            Factory::InlineService(inline.class(), method)
        } else {
            Factory::Class(string(&first), method)
        });
    }
    Some(Factory::Function(string(&factory)))
}

/// `$definition->getMethodCalls()`: each call's method.
pub fn method_calls(definition: &Definition) -> Vec<(String, bool)> {
    definition
        .method_calls()
        .values()
        .map(|call| match call {
            Value::Array(call) => {
                let mut values = call.values();
                let method = values.next().map_or_default(string);
                let returns_clone = values.nth(1).is_some_and(Value::is_truthy);
                (method, returns_clone)
            }
            _ => (String::new(), false),
        })
        .collect()
}

/// `$definition->getDeprecation($id)['message']`.
pub fn deprecation_message(definition: &Definition, id: Option<&str>) -> String {
    definition
        .deprecation(id.unwrap_or_default())
        .map_or_default(|deprecation| deprecation.message)
}
