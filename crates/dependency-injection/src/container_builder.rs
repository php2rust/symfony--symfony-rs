//! Port of Symfony\Component\DependencyInjection\ContainerBuilder.php.
//!
//! The builder holds what the compiler passes and the Rust emitter read:
//! definitions, aliases, parameters, tags, autoconfiguration, extension
//! configs, env placeholders and their counters, removed ids and tracked
//! resources. The base-container behaviour the builder relies on
//! (`Container::set()`, `has()`, `get()` up to creating a service,
//! `getEnv()`, `compile()`, the parameter accessors) is written here,
//! in this module, rather than in a port of `Container.php`.
//!
//! Differences that a build-time port cannot avoid:
//!
//! - `get()` creates services through the Rust implementations of their
//!   constructors, factories and configurators that the [`ClassRegistry`]
//!   holds (see the `create` module). Lazy services, closures, and the
//!   run-time objects of the argument classes (closures, generators,
//!   locators) fail with an error that says so: the Rust emitter
//!   replaces them. `get('service_container')` (the builder itself)
//!   fails the same way.
//! - Reflection reads the [`ClassRegistry`] (`getReflectionClass()`,
//!   `addObjectResource()`). A class the registry does not know (a pass
//!   written in Rust, say) has no PHP file, so `addObjectResource()`
//!   tracks nothing for it.
//! - `getReflectionClass()` tracks a `ClassExistenceResource` or a
//!   `ReflectionClassResource` over the class registry (PLAN.md decision
//!   17), which also gives the Composer autoloader's PSR-4 prefixes and
//!   the vendor directories. Only
//!   `addResource()` of a `ClassExistenceResource` and
//!   `getReflectionClass()` read `inVendors()`; every file resource is
//!   tracked.
//! - Env vars are read through an [`EnvVarResolver`] that the build
//!   sets (`EnvVarProcessor` and the processors locator); without one,
//!   resolving an env var fails.
//! - An expression is evaluated with `$this` moved into a shared handle
//!   (`container` is that handle as an object, as `service_container`
//!   is), and moved back after. `willBeAvailable()` (Composer's
//!   `InstalledVersions`) is not ported.
//! - A custom `ParameterBagInterface` cannot be passed: the bag is the
//!   crate's [`ParameterBag`].
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_config::composer;
use symfony_config::resource::class_index::{ClassIndex, with_class_index};
use symfony_config::resource::{
    ClassExistenceResource, DirectoryResource, FileExistenceResource, FileResource, GlobResource,
    ReflectedClass, ReflectionClassResource, ResourceInterface, SelfCheckingResourceInterface,
    xxh128,
};
use symfony_deprecation_contracts::trigger_deprecation;

use crate::alias::Alias;
use crate::argument::{
    AbstractArgument, BoundArgument, EnvClosureArgument, IteratorArgument, LazyProxyArgument,
    ServiceClosureArgument, ServiceLocatorArgument, TaggedClassMapArgument,
};
use crate::class_metadata::{AttributeMetadata, ClassMetadata, ClassRegistry, Reflector};
use crate::compiler::{
    Compiler, Pass, PassConfig, PassType, ResolveEnvPlaceholdersPass, ResolveLazyProxyPass,
};
use crate::container_interface::{CONTAINER_INTERFACE, InvalidBehavior};
use crate::container_link::{ContainerHandle, Services, Shared};
use crate::definition::Definition;
use crate::exception::{Error, ErrorKind, Result};
use crate::extension::ExtensionInterface;
use crate::id_map::IdMap;
use crate::kernel::BundleClasses;
use crate::parameter_bag::{EnvPlaceholderMap, ParameterBag, escape_value};
use crate::reference::{Parameter, Reference};

#[path = "container_builder_create.rs"]
mod create;
#[path = "container_builder_env.rs"]
mod env;
#[path = "container_builder_lazy.rs"]
mod lazy;
#[path = "container_builder_park.rs"]
mod park;

/// `Symfony\Component\DependencyInjection\Container`.
pub const CONTAINER_CLASS: &str = "Symfony\\Component\\DependencyInjection\\Container";

/// `ContainerBuilder::ANONYMOUS_ID_REGEXP`.
pub const ANONYMOUS_ID_REGEXP: &str = "/^\\.\\d+_[^~]*+~[._a-zA-Z\\d]{7}$/";

/// The parameters [`ContainerBuilder::add_build_parameters`] adds.
const BUILD_PARAMETERS: [&str; 4] = [
    "container.build_hash",
    "container.build_id",
    "container.build_time",
    "container.runtime_mode",
];

/// `INTERNAL_TYPES`.
const INTERNAL_TYPES: [&str; 11] = [
    "int", "float", "string", "bool", "resource", "object", "array", "null", "callable",
    "iterable", "mixed",
];

/// The `$format` of `resolveEnvPlaceholders()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvFormat {
    /// `null`: back to `%env(NAME)%`.
    Placeholder,
    /// A `sprintf()` format of the env var name.
    Sprintf(String),
    /// `true`: the env vars' values.
    Resolve,
}

/// The path of a file, directory or glob resource.
fn resource_path(resource: &dyn ResourceInterface) -> Option<String> {
    let resource = resource.as_any()?;
    let path = if let Some(glob) = resource.downcast_ref::<GlobResource>() {
        glob.get_prefix()
    } else if let Some(existence) = resource.downcast_ref::<FileExistenceResource>() {
        existence.get_resource()
    } else if let Some(file) = resource.downcast_ref::<FileResource>() {
        file.get_resource()
    } else {
        resource.downcast_ref::<DirectoryResource>()?.get_resource()
    };
    Some(String::from_utf8_lossy(path).into_owned())
}

/// The `$trackContents` of `fileExists()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackContents {
    /// `false`.
    No,
    /// `true`.
    Yes,
    /// A pattern for the directory's contents (`""` and `"0"` count as
    /// `false`, as in PHP).
    Pattern(String),
}

impl TrackContents {
    fn is_truthy(&self) -> bool {
        match self {
            Self::No => false,
            Self::Yes => true,
            Self::Pattern(p) => php2rs_compatibility_tools::value::string::truthy(p.as_bytes()),
        }
    }
}

/// Reads env vars for `getEnv()`: `$processor->getEnv($prefix, $name,
/// $getEnv)` of the processor that the prefix selects
/// (`container.env_var_processors_locator`, else `EnvVarProcessor`).
/// `prefix` is empty for a name without one; `parameters` are the
/// container's (the `env(NAME)` defaults `EnvVarProcessor` reads), and
/// `get_env` reads another env var through the builder.
pub trait EnvVarResolver: Send + Sync {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value>;

    /// The `$_ENV` and `$_SERVER` the variables are read from, when they
    /// are a kernel's and not the process's: the services that read PHP's
    /// superglobals get them.
    fn globals(&self) -> Option<crate::class_metadata::SharedGlobals> {
        None
    }
}

/// A callable registered by `registerAttributeForAutoconfiguration()`:
/// `function (ChildDefinition $definition, $attribute, \Reflector
/// $reflector)`.
pub type AttributeConfigurator =
    Arc<dyn Fn(&Definition, &AttributeMetadata, &Reflector) -> Result<()> + Send + Sync>;

/// The third parameter of an attribute configurator, which upstream's
/// `AttributeAutoconfigurationPass` reflects to choose the reflectors the
/// configurator is called with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AttributeConfiguratorReflector {
    /// Two parameters or fewer: called for class attributes.
    #[default]
    None,
    /// The third parameter's declared types (`ReflectionClass`,
    /// `ReflectionMethod`, `ReflectionProperty`, `ReflectionParameter`,
    /// `Reflector`).
    Typed(Vec<String>),
    /// An untyped third parameter: its name, and the callable's file and
    /// start line.
    Untyped {
        name: String,
        file: String,
        line: i64,
    },
}

fn configurator_key(configurator: &AttributeConfigurator) -> usize {
    Arc::as_ptr(configurator).cast::<()>() as usize
}

/// The target of `setAlias()`: an id or an `Alias`.
#[derive(Debug, Clone)]
pub enum AliasTarget {
    Id(String),
    Alias(Alias),
}

impl From<&str> for AliasTarget {
    fn from(id: &str) -> Self {
        Self::Id(id.to_string())
    }
}

impl From<String> for AliasTarget {
    fn from(id: String) -> Self {
        Self::Id(id)
    }
}

impl From<Alias> for AliasTarget {
    fn from(alias: Alias) -> Self {
        Self::Alias(alias)
    }
}

impl From<&Alias> for AliasTarget {
    fn from(alias: &Alias) -> Self {
        Self::Alias(alias.clone())
    }
}

/// A shared resource, as `getResources()` lists them.
pub type Resource = Arc<dyn ResourceInterface>;

/// The services created during one `get()` (`$inlineServices`): an
/// array passed by reference, so a clone is the same array, as the one a
/// `RewindableGenerator` closure captures with `use (&$inlineServices)`.
#[derive(Clone)]
struct InlineServices(Arc<std::sync::Mutex<IdMap<Value>>>);

impl InlineServices {
    fn new() -> Self {
        Self(Arc::new(std::sync::Mutex::new(IdMap::new())))
    }

    /// `$inlineServices[$id] ?? null`.
    fn get(&self, id: &str) -> Option<Value> {
        lock(&self.0).get(id).cloned()
    }

    /// `$inlineServices[$id] = $service`.
    fn insert(&self, id: &str, service: Value) {
        lock(&self.0).insert(id, service);
    }

    /// `unset($inlineServices[$id])`.
    fn remove(&self, id: &str) {
        lock(&self.0).remove(id);
    }
}

/// The inline services that the generators of a builder captured. They
/// hold the service a generator was made for, which holds the generator:
/// a ring that PHP's cycle collector frees. A generator cannot run
/// without its builder, so the builder empties them when it is dropped.
#[derive(Default)]
struct CapturedInlineServices(Vec<std::sync::Weak<std::sync::Mutex<IdMap<Value>>>>);

impl CapturedInlineServices {
    fn add(&mut self, inline: &InlineServices) {
        if self.0.len() == self.0.capacity() {
            self.0.retain(|captured| captured.strong_count() > 0);
        }
        self.0.push(Arc::downgrade(&inline.0));
    }

    fn clear(&mut self) {
        for captured in self.0.drain(..).filter_map(|captured| captured.upgrade()) {
            // dropped unlocked: the services may hold the array itself
            let services = std::mem::replace(&mut *lock(&captured), IdMap::new());
            drop(services);
        }
    }
}

impl Drop for CapturedInlineServices {
    fn drop(&mut self) {
        self.clear();
    }
}

fn config_error(e: &symfony_config::Error) -> Error {
    crate::loader::from_config_error(e)
}

pub(crate) fn object_creation_error(what: &str) -> Error {
    Error::logic(format!(
        "{what} needs PHP object creation, which this build-time port does not do; the Rust emitter replaces it."
    ))
}

/// `'.' !== ($id[0] ?? '-')`.
fn is_dotted(id: &str) -> bool {
    id.starts_with('.')
}

/// The service-id check of `setDefinition()` and `setAlias()`: empty,
/// ending in `\`, or holding NUL, CR, LF or `'`.
fn is_invalid_id(id: &str) -> bool {
    id.is_empty() || id.ends_with('\\') || id.contains(['\0', '\r', '\n', '\''])
}

/// The variables of a service expression.
fn expression_values(container: Value, args: Option<Value>) -> PhpArray {
    let mut values = PhpArray::new();
    values.insert("container", container);
    if let Some(args) = args {
        values.insert("args", args);
    }
    values
}

/// How many hold the object `value` is.
fn holders_of(value: &Value) -> usize {
    match value {
        Value::Object(object) => Arc::strong_count(object),
        _ => 0,
    }
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|i| i == item) {
        list.push(item.to_string());
    }
}

/// The names and values that `set_parameter()` got.
pub(crate) type SetParameters = Arc<Mutex<Vec<(String, Value)>>>;

/// `ContainerBuilder`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct ContainerBuilder {
    // Container
    parameter_bag: ParameterBag,
    services: Services,
    privates: Services,
    /// `$factories`: what a `Container` subclass sets there
    /// (`TestContainer` replacing a non-shared service).
    factories: IdMap<Value>,
    loading: Vec<String>,
    resolving: Vec<String>,
    env_cache: IdMap<Value>,
    compiled: bool,

    // ContainerBuilder
    extensions: IdMap<Arc<dyn ExtensionInterface>>,
    definitions: IdMap<Definition>,
    alias_definitions: IdMap<Alias>,
    resources: IdMap<Resource>,
    /// The configs of each extension with their rank in the load order
    /// (`$extensionConfigRanks`), negative when prepended.
    extension_configs: IdMap<Vec<(i64, Value)>>,
    last_extension_config_rank: i64,
    compiler: Compiler,
    track_resources: bool,
    used_tags: Vec<String>,
    env_placeholders: EnvPlaceholderMap,
    /// Whether service arguments read their env vars when the service is
    /// created, as the dumped container does.
    run_time_envs: bool,
    /// Whether `initialized()` follows the aliases, as the dumped
    /// container's `$aliases` do.
    dumped: bool,
    env_counters: IdMap<i64>,
    /// `$inlinedEnvVars`: the env vars resolved to their value.
    inlined_env_vars: Vec<String>,
    autoconfigured_instanceof: IdMap<Definition>,
    autoconfigured_attributes: IdMap<Vec<AttributeConfigurator>>,
    removed_ids: IdMap<bool>,
    removed_binding_ids: Vec<i64>,
    class_reflectors: HashMap<String, Option<Arc<ClassMetadata>>>,
    classes: Arc<ClassRegistry>,
    /// The bundle classes `new $class()` can create: the kernel's.
    bundle_classes: BundleClasses,
    env_var_resolver: Option<Arc<dyn EnvVarResolver>>,
    /// `MergeExtensionConfigurationContainerBuilder`'s `$extensionClass`.
    merge_extension_class: Option<String>,
    /// The parameters set while an extension loads, for the resolver of
    /// the options that are inlined at compile time.
    set_parameters: Option<SetParameters>,
    /// The third parameter of each attribute configurator, by its address.
    attribute_configurator_reflectors: HashMap<usize, AttributeConfiguratorReflector>,
    /// The builder as it is shared (`$this` in the closures
    /// `doResolveServices()` creates): what a `RewindableGenerator` or a
    /// `ServiceLocator` created here resolves through, later.
    shared: Option<Shared<std::sync::Mutex<Self>>>,
    /// `service_container`: the one object `$this` is, while something
    /// holds it.
    this: Option<std::sync::Weak<dyn php2rs_compatibility_tools::value::PhpObject>>,
    captured_inline_services: CapturedInlineServices,
    /// `Container::$resetMap`: the non-shared services tracked for reset.
    reset_map: Option<crate::services_resetter::ResetMap>,
    /// `$proxyInstantiator`.
    proxy_instantiator: Option<Arc<dyn crate::lazy_proxy::InstantiatorInterface + Send + Sync>>,
    /// `$expressionLanguageProviders`.
    expression_language_providers: Vec<crate::expression_language::Provider>,
    /// `$expressionLanguage`.
    expression_language: Option<Arc<symfony_expression_language::ExpressionLanguage>>,
}

impl std::fmt::Debug for ContainerBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContainerBuilder")
            .field("definitions", &self.definitions)
            .field("aliases", &self.alias_definitions)
            .field("parameters", self.parameter_bag.all())
            .field("compiled", &self.compiled)
            .finish_non_exhaustive()
    }
}

impl Default for ContainerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// A builder whose last owner let it go lives on in the services that
/// still hold a handle of it ([`crate::container_link`]).
impl Drop for ContainerBuilder {
    fn drop(&mut self) {
        let Some(survival) = self.shared.as_ref().and_then(Shared::let_go) else {
            return;
        };
        self.captured_inline_services.clear();
        drop(self.services.release());
        drop(self.privates.release());
        if !survival.is_held() {
            return;
        }
        let mut builder = std::mem::take(self);
        let container = Arc::new_cyclic(|this| {
            builder.shared = Some(survival.shared(this.clone()));
            std::sync::Mutex::new(builder)
        });
        survival.keep(container);
    }
}

impl ContainerBuilder {
    /// `new ContainerBuilder()`: with an `EnvPlaceholderParameterBag`.
    pub fn new() -> Self {
        let mut bag = ParameterBag::default();
        if let Ok(env_bag) = ParameterBag::env_placeholder(&PhpArray::new()) {
            bag = env_bag;
        }
        Self::with_parameter_bag(bag)
    }

    /// `new ContainerBuilder($parameterBag)`.
    pub fn with_parameter_bag(parameter_bag: ParameterBag) -> Self {
        let mut builder = Self {
            parameter_bag,
            services: Services::default(),
            privates: Services::default(),
            factories: IdMap::new(),
            loading: Vec::new(),
            resolving: Vec::new(),
            env_cache: IdMap::new(),
            compiled: false,
            extensions: IdMap::new(),
            definitions: IdMap::new(),
            alias_definitions: IdMap::new(),
            resources: IdMap::new(),
            extension_configs: IdMap::new(),
            last_extension_config_rank: 0,
            compiler: Compiler::new(),
            track_resources: true,
            used_tags: Vec::new(),
            env_placeholders: EnvPlaceholderMap::new(),
            run_time_envs: false,
            dumped: false,
            env_counters: IdMap::new(),
            inlined_env_vars: Vec::new(),
            autoconfigured_instanceof: IdMap::new(),
            autoconfigured_attributes: IdMap::new(),
            removed_ids: IdMap::new(),
            removed_binding_ids: Vec::new(),
            class_reflectors: HashMap::new(),
            classes: Arc::new(ClassRegistry::new()),
            bundle_classes: BundleClasses::new(),
            env_var_resolver: None,
            merge_extension_class: None,
            set_parameters: None,
            attribute_configurator_reflectors: HashMap::new(),
            shared: None,
            this: None,
            captured_inline_services: CapturedInlineServices::default(),
            reset_map: None,
            proxy_instantiator: None,
            expression_language_providers: Vec::new(),
            expression_language: None,
        };
        let container = Definition::with_class(CONTAINER_INTERFACE);
        container.set_synthetic(true).set_public(true);
        builder.definitions.insert("service_container", container);
        builder
    }

    /// `require $cachePath`: a new container with what this compiled one
    /// was compiled to, and without its services.
    pub(crate) fn instantiate(&self) -> Self {
        let mut container = Self::with_parameter_bag(self.parameter_bag.clone());
        container.definitions = self.definitions.clone();
        container.alias_definitions = self.alias_definitions.clone();
        container.extensions = self.extensions.clone();
        container.compiled = self.compiled;
        container.compiler = self.compiler.clone();
        container.env_placeholders = self.env_placeholders.clone();
        container.run_time_envs = self.run_time_envs;
        container.dumped = self.dumped;
        container.env_counters = self.env_counters.clone();
        container
            .inlined_env_vars
            .clone_from(&self.inlined_env_vars);
        container.removed_ids = self.removed_ids.clone();
        container.classes = Arc::clone(&self.classes);
        container.bundle_classes = self.bundle_classes.clone();
        container
            .env_var_resolver
            .clone_from(&self.env_var_resolver);
        container
            .proxy_instantiator
            .clone_from(&self.proxy_instantiator);
        container
            .expression_language_providers
            .clone_from(&self.expression_language_providers);
        container
    }

    /// `new MergeExtensionConfigurationContainerBuilder($extension,
    /// $parameterBag)`: the container an extension loads into, which
    /// refuses the methods that would have no effect from an extension
    /// (`registerExtension()` is not refused: it cannot fail here).
    pub fn for_extension(extension_class: &str, parameter_bag: ParameterBag) -> Self {
        let mut builder = Self::with_parameter_bag(parameter_bag);
        builder.merge_extension_class = Some(extension_class.to_string());
        builder
    }

    /// `$container instanceof MergeExtensionConfigurationContainerBuilder`:
    /// the extension class it was created for.
    pub fn merge_extension_class(&self) -> Option<&str> {
        self.merge_extension_class.as_deref()
    }

    // ----- build-time inputs of this port -----

    /// The service creator of this container's class registry.
    pub fn creator(&self) -> crate::service_creator::ServiceCreator {
        crate::service_creator::ServiceCreator::new(self.classes.clone()).with_globals(
            self.env_var_resolver
                .as_ref()
                .and_then(|resolver| resolver.globals()),
        )
    }

    /// The class metadata that stands for PHP's reflection.
    pub fn class_registry(&self) -> Arc<ClassRegistry> {
        self.classes.clone()
    }

    /// Sets the class metadata.
    pub fn set_class_registry(&mut self, classes: Arc<ClassRegistry>) {
        self.classes = classes;
        self.class_reflectors.clear();
    }

    /// Sets the bundle classes a compiler pass may instantiate by name
    /// (`class_exists($bundle)` and `new $bundle()`): the kernel's.
    pub fn set_bundle_classes(&mut self, classes: BundleClasses) {
        self.bundle_classes = classes;
    }

    /// The bundle classes a compiler pass may instantiate by name.
    pub fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    /// Sets what reads env vars for `getEnv()`.
    pub fn set_env_var_resolver(&mut self, resolver: Arc<dyn EnvVarResolver>) {
        self.env_var_resolver = Some(resolver);
    }

    /// Reads env vars from where `other` does: PHP's `$_ENV` is the same
    /// for every container.
    pub(crate) fn share_env_vars(&mut self, other: &Self) {
        self.env_var_resolver.clone_from(&other.env_var_resolver);
    }

    /// What reads env vars for `getEnv()`: the one set, else
    /// `new EnvVarProcessor($this)` on the process environment.
    pub fn env_var_resolver(&self) -> Arc<dyn EnvVarResolver> {
        self.env_var_resolver
            .clone()
            .unwrap_or_else(|| Arc::new(DefaultEnvVarResolver))
    }

    // ----- Container -----

    /// `isCompiled()`.
    pub fn is_compiled(&self) -> bool {
        self.compiled
    }

    /// Makes the compiled builder create services as the container
    /// `PhpDumper` writes from it does: each env placeholder in a
    /// service's arguments, properties and method calls is the env
    /// var's value (`$container->getEnv()`), read when the service is
    /// created. A kernel boots on the builder itself, so it needs this.
    pub fn resolve_envs_at_run_time(&mut self) {
        self.run_time_envs = true;
    }

    /// Makes the compiled builder run as the container `PhpDumper` writes
    /// from it, which a kernel boots on: its env placeholders read when a
    /// service is created ([`Self::resolve_envs_at_run_time`]), and
    /// `initialized()` of an alias that of the service it names (the
    /// dumped container's `$aliases`, every alias left once compiled), and
    /// a service that is not shared made each time an iterator gives it.
    /// The dumped container does not have the services that a compiler
    /// pass created.
    pub fn run_as_dumped_container(&mut self) {
        drop(self.services.clear());
        drop(self.privates.clear());
        self.resolve_envs_at_run_time();
        self.dumped = true;
    }

    /// `value` with its env placeholders read, when
    /// [`Self::resolve_envs_at_run_time`] was called.
    pub(crate) fn run_time_envs(&mut self, value: Value) -> Result<Value> {
        if !self.run_time_envs || self.env_placeholders.is_empty() {
            return Ok(value);
        }
        match value {
            // Objects (references, inline definitions, arguments) are
            // resolved when they are themselves.
            Value::String(_) => self.resolve_env_placeholders(value, &EnvFormat::Resolve, None),
            Value::Array(array) => {
                let mut result = PhpArray::new();
                for (key, v) in array.iter() {
                    let key = match key {
                        Key::Str(_) => {
                            let resolved = self.run_time_envs(Value::from(key.clone()))?;
                            Key::from_value(&resolved).unwrap_or_else(|| key.clone())
                        }
                        Key::Int(_) => key.clone(),
                    };
                    result.insert(key, self.run_time_envs(v.clone())?);
                }
                Ok(Value::Array(result))
            }
            other => Ok(other),
        }
    }

    /// `getParameterBag()`.
    pub fn get_parameter_bag(&self) -> &ParameterBag {
        &self.parameter_bag
    }

    /// `getParameterBag()`, to change it.
    pub fn get_parameter_bag_mut(&mut self) -> &mut ParameterBag {
        &mut self.parameter_bag
    }

    /// `getParameter($name)`.
    pub fn get_parameter(&self, name: &str) -> Result<Value> {
        self.parameter_bag.get(name)
    }

    /// `hasParameter($name)`.
    pub fn has_parameter(&self, name: &str) -> bool {
        self.parameter_bag.has(name)
    }

    /// `setParameter($name, $value)`.
    pub fn set_parameter(&mut self, name: &str, value: impl Into<Value>) -> Result<()> {
        let value = value.into();
        if let Some(parameters) = &self.set_parameters {
            parameters
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((name.to_owned(), value.clone()));
        }
        self.parameter_bag.set(name, value)
    }

    /// The parameters that `set_parameter()` sets from now on, in their
    /// order.
    pub(crate) fn record_set_parameters(&mut self) -> SetParameters {
        Arc::clone(self.set_parameters.get_or_insert_default())
    }

    /// `Container::reset()`: resets the services, ignoring their errors,
    /// then forgets every service, the env cache and the factories a
    /// subclass set. The `services_resetter` does it when there is one; if
    /// not, the `ResetInterface` services that are not uninitialized lazy
    /// objects are reset.
    pub fn reset(&mut self) {
        // A failing reset does not stop the others.
        let _ = self.do_reset(false);
    }

    /// `Container::reset(true)`: the container is being shut down. Returns
    /// the first error, after everything was reset.
    pub fn shutdown(&mut self) -> Result<()> {
        self.do_reset(true).map_or(Ok(()), Err)
    }

    fn do_reset(&mut self, shutdown: bool) -> Option<Error> {
        let this = self.this.as_ref().and_then(std::sync::Weak::upgrade);
        let is_this = |service: &Value| match (&this, service) {
            (Some(this), Value::Object(object)) => Arc::ptr_eq(this, object),
            _ => false,
        };
        // `reset()` and the destructors may call the builder back
        let throwable = match self.get("services_resetter", InvalidBehavior::Null) {
            Ok(Some(resetter)) if !resetter.is_null() => self.parked(|| {
                crate::service_object::reset_services(&[resetter], true, shutdown, &is_this)
            }),
            Ok(_) => {
                let services = self.services.union(&self.privates);
                self.parked(|| {
                    crate::service_object::reset_services(&services, false, shutdown, &is_this)
                })
            }
            Err(e) => Some(e),
        };
        self.env_cache = IdMap::new();
        let shared = self.services.clear();
        self.factories = IdMap::new();
        let private = self.privates.clear();
        self.reset_map = None;
        self.parked(|| drop((shared, private)));
        throwable
    }

    /// `trackForReset($instance, $resetMethods)`.
    fn track_for_reset(
        &mut self,
        instance: &Value,
        reset_methods: Vec<crate::services_resetter::ResetMethod>,
    ) {
        if let Value::Object(object) = instance {
            self.get_reset_map().insert(object, reset_methods);
        }
    }

    /// `resetEnvCache()`: env vars are read again.
    pub fn reset_env_cache(&mut self) {
        self.env_cache = IdMap::new();
    }

    /// `setProxyInstantiator($proxyInstantiator)`. Only a
    /// [`RealServiceInstantiator`](crate::lazy_proxy::RealServiceInstantiator)
    /// changes what the builder does (no proxies); with any other, the
    /// builder makes its own lazy proxies, as `LazyServiceInstantiator`
    /// would.
    pub fn set_proxy_instantiator(
        &mut self,
        proxy_instantiator: Arc<dyn crate::lazy_proxy::InstantiatorInterface + Send + Sync>,
    ) {
        self.proxy_instantiator = Some(proxy_instantiator);
    }

    /// `getResetMap()`: the `\WeakMap` of the non-shared services tracked
    /// for reset.
    pub fn get_reset_map(&mut self) -> crate::services_resetter::ResetMap {
        self.reset_map.get_or_insert_with(Default::default).clone()
    }

    /// Whether `value` is this builder's `service_container` object.
    fn is_this(&self, value: &Value) -> bool {
        let this = self.this.as_ref().and_then(std::sync::Weak::upgrade);
        match (&this, value) {
            (Some(this), Value::Object(object)) => Arc::ptr_eq(this, object),
            _ => false,
        }
    }

    /// `$this` as a value, while this builder is shared: the same object
    /// as long as something holds it.
    fn this(&mut self) -> Option<Value> {
        let shared = self.shared.as_ref()?;
        let this = self.this.as_ref().and_then(std::sync::Weak::upgrade);
        let this = if let Some(this) = this {
            crate::container_link::mark_handle();
            this
        } else {
            let this = lazy::container(shared.handle());
            self.this = Some(Arc::downgrade(&this));
            this
        };
        Some(Value::Object(this))
    }

    /// `initialized($id)`: `Container::initialized()`, which follows an
    /// alias of the dumped container ([`Self::run_as_dumped_container`]).
    pub fn initialized(&self, id: &str) -> bool {
        let mut id = id.to_owned();
        if self.dumped {
            // `$aliases` names the service an alias resolves to
            for _ in 0..=self.alias_definitions.len() {
                match self.alias_definitions.get(&id) {
                    Some(alias) => id = alias.id(),
                    None => break,
                }
            }
        }
        id != "service_container" && self.services.contains_key(&id)
    }

    /// `Container::has($id)`.
    fn container_has(&self, id: &str) -> bool {
        self.services.contains_key(id) || id == "service_container"
    }

    /// `Container::get($id, $invalidBehavior)` with `make()`: the builder
    /// has no factories, file map or method map.
    fn container_get(
        &mut self,
        id: &str,
        invalid_behavior: InvalidBehavior,
    ) -> Result<Option<Value>> {
        if let Some(service) = self.services.get(id) {
            return Ok(Some(service));
        }
        if id == "service_container" {
            let Some(this) = self.this() else {
                return Err(object_creation_error(
                    "Getting \"service_container\" (the container itself) of a builder that is not shared",
                ));
            };
            return Ok(Some(this));
        }
        if let Some(factory) = self.factories.get(id).cloned() {
            let container = self.this().unwrap_or_default();
            let service =
                crate::container::call_factory(&factory, container, id, invalid_behavior)?;
            return Ok(match service {
                Value::Null => None,
                service => Some(service),
            });
        }
        if self.loading.iter().any(|l| l == id) {
            let mut path = self.loading.clone();
            path.push(id.to_string());
            return Err(Error::service_circular_reference(id, path));
        }
        if invalid_behavior == InvalidBehavior::Exception {
            if id.is_empty() {
                return Err(Error::service_not_found(id, None, Vec::new(), None));
            }
            if self.removed_ids.contains_key(id) {
                return Err(Error::service_not_found(
                    id,
                    None,
                    Vec::new(),
                    Some(format!(
                        "The \"{id}\" service or alias has been removed or inlined when the container was compiled. You should either make it public, or stop using the container directly and use dependency injection instead."
                    )),
                ));
            }
            let mut alternatives = Vec::new();
            for known in self.get_service_ids() {
                if known.is_empty() || known.starts_with('.') {
                    continue;
                }
                let lev = php2rs_compatibility_tools::value::string::levenshtein(
                    id.as_bytes(),
                    known.as_bytes(),
                );
                #[expect(clippy::cast_precision_loss, reason = "PHP's `strlen($id) / 3`")]
                let limit = id.len() as f64 / 3.0;
                #[expect(clippy::cast_precision_loss, reason = "PHP's int and float comparison")]
                if lev as f64 <= limit || known.contains(id) {
                    alternatives.push(known);
                }
            }
            return Err(Error::service_not_found(id, None, alternatives, None));
        }
        Ok(None)
    }

    // ----- resources -----

    /// `setResourceTracking($track)`.
    pub fn set_resource_tracking(&mut self, track: bool) {
        self.track_resources = track;
    }

    /// `isTrackingResources()`.
    pub fn is_tracking_resources(&self) -> bool {
        self.track_resources
    }

    /// `registerExtension($extension)`.
    pub fn register_extension(&mut self, extension: Arc<dyn ExtensionInterface>) {
        self.extensions.insert(extension.get_alias(), extension);
    }

    /// `getExtension($name)`.
    pub fn get_extension(&self, name: &str) -> Result<Arc<dyn ExtensionInterface>> {
        self.extensions.get(name).cloned().ok_or_else(|| {
            Error::logic(format!("Container extension \"{name}\" is not registered."))
        })
    }

    /// `getExtensions()`.
    pub fn get_extensions(&self) -> &IdMap<Arc<dyn ExtensionInterface>> {
        &self.extensions
    }

    /// `hasExtension($name)`.
    pub fn has_extension(&self, name: &str) -> bool {
        self.extensions.contains_key(name)
    }

    /// `getResources()`.
    pub fn get_resources(&self) -> Vec<Resource> {
        self.resources.values().cloned().collect()
    }

    /// `addResource($resource)`: keyed by its string form.
    pub fn add_resource(&mut self, resource: Resource) -> &mut Self {
        if !self.track_resources {
            return self;
        }
        if resource_path(resource.as_ref()).is_some_and(|path| self.in_vendors(&path)) {
            return self;
        }
        let existence = resource
            .as_any()
            .and_then(|r| r.downcast_ref::<ClassExistenceResource>())
            .map(|r| r.get_resource().to_owned());
        if let Some(class) = existence {
            if self.class_resource_in_vendor(&class) {
                return self;
            }
            self.resources.insert(class, resource);
            return self;
        }
        let key = String::from_utf8_lossy(&resource.to_string()).into_owned();
        self.resources.insert(key, resource);
        self
    }

    /// Whether `addResource()` skips the `ClassExistenceResource` of
    /// `class`: an existing class declared in a vendor directory, or a
    /// missing one that no PSR-4 prefix of the Composer autoloader maps
    /// to a directory outside the vendors (no autoloader of the
    /// application would load it). An autoloader that is not Composer's
    /// may load anything.
    fn class_resource_in_vendor(&mut self, class: &str) -> bool {
        let index: Arc<dyn ClassIndex> = self.classes.clone();
        let fresh = with_class_index(index, || {
            ClassExistenceResource::new(class, Some(false)).is_fresh(1)
        });
        if fresh.is_ok_and(|fresh| !fresh) {
            let file = self
                .classes
                .reflect(class)
                .ok()
                .flatten()
                .and_then(|c| c.file.clone());
            return file.is_some_and(|f| self.in_vendors(&f));
        }
        let classes = Arc::clone(&self.classes);
        let Some(psr4) = classes.psr4() else {
            return false;
        };
        let mut in_vendor = true;
        for (prefix, dirs) in psr4 {
            if !class.starts_with(prefix.as_str()) {
                continue;
            }
            for dir in dirs {
                let Some(dir) = symfony_finder::fs::realpath(dir.as_bytes()) else {
                    continue;
                };
                in_vendor = self.in_vendors(&String::from_utf8_lossy(&dir));
                if !in_vendor {
                    return false;
                }
            }
        }
        in_vendor
    }

    /// `setResources($resources)`.
    pub fn set_resources(&mut self, resources: IdMap<Resource>) -> &mut Self {
        if self.track_resources {
            self.resources = resources;
        }
        self
    }

    /// `addObjectResource($object)` for the class `class`: the files of
    /// its interfaces, its class chain and its traits.
    pub fn add_object_resource(&mut self, class: &str) -> Result<&mut Self> {
        if !self.track_resources {
            return Ok(self);
        }
        let Some(metadata) = self.classes.class(class) else {
            return Ok(self);
        };
        for interface in self.classes.interface_names(&metadata) {
            if let Some(file) = self.classes.class(&interface).and_then(|i| i.file.clone())
                && path_exists(&file)
            {
                self.file_exists(&file, &TrackContents::Yes)?;
            }
        }
        let mut current = Some(metadata);
        while let Some(c) = current {
            if let Some(file) = &c.file
                && path_exists(file)
            {
                self.file_exists(file, &TrackContents::Yes)?;
            }
            for name in &c.traits {
                self.add_object_resource(name)?;
            }
            current = c.parent.as_deref().and_then(|p| self.classes.class(p));
        }
        Ok(self)
    }

    /// `getReflectionClass($class, $throw)`: the class's metadata after
    /// resolving parameters in its name; `None` for a falsy name, an
    /// internal type or a class that does not exist. A class whose
    /// ancestor is missing fails with a `ReflectionException` when
    /// `throw` is set.
    pub fn get_reflection_class(
        &mut self,
        class: Option<&str>,
        throw: bool,
    ) -> Result<Option<Arc<ClassMetadata>>> {
        let Some(class) = class else {
            return Ok(None);
        };
        let resolved = self.parameter_bag.resolve_value(&Value::from(class), &[])?;
        if !resolved.is_truthy() {
            return Ok(None);
        }
        let class = resolved
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        if INTERNAL_TYPES.contains(&class.as_str()) {
            return Ok(None);
        }
        let mut resource = None;
        let reflector = if let Some(cached) = self.class_reflectors.get(&class) {
            cached.clone()
        } else {
            // `new ClassExistenceResource($class, false)`, fresh while the
            // class does not exist.
            let existence = ClassExistenceResource::new(&class, Some(false));
            let index: Arc<dyn ClassIndex> = self.classes.clone();
            let found = with_class_index(index, || existence.is_fresh(0));
            resource = Some(existence);
            match found {
                Ok(false) => self.classes.reflect(&class).ok().flatten(),
                Err(e) if throw => {
                    return Err(Error::new(
                        ErrorKind::Other(e.class().name().to_owned()),
                        String::from_utf8_lossy(e.get_message()).into_owned(),
                    ));
                }
                // Fresh: the class does not exist.
                Ok(true) | Err(_) => None,
            }
        };
        if self.track_resources {
            match &reflector {
                None => {
                    let resource = resource
                        .unwrap_or_else(|| ClassExistenceResource::new(&class, Some(false)));
                    self.add_resource(Arc::new(resource));
                }
                Some(reflected) if !reflected.is_internal => {
                    if !reflected
                        .file
                        .as_deref()
                        .is_some_and(|f| self.in_vendors(f))
                    {
                        let vendors: Vec<Vec<u8>> = self
                            .classes
                            .vendors()
                            .iter()
                            .map(|v| v.as_bytes().to_vec())
                            .collect();
                        let resource = ReflectionClassResource::new(
                            &self.reflected_class(reflected),
                            &vendors,
                        );
                        self.add_resource(Arc::new(resource));
                    }
                }
                Some(_) => {}
            }
            self.class_reflectors.insert(class, reflector.clone());
        }
        Ok(reflector)
    }

    /// The `\ReflectionClass` a `ReflectionClassResource` reads: the
    /// files of the class's interfaces, then of the class, its traits and
    /// its parents (`loadFiles()`), and the signature hash the converter
    /// recorded (none: an empty hash, the class being fixed at build
    /// time).
    fn reflected_class(&self, class: &ClassMetadata) -> ReflectedClass {
        fn load(registry: &ClassRegistry, class: &ClassMetadata, files: &mut Vec<Vec<u8>>) {
            for interface in registry.interface_names(class) {
                if let Some(interface) = registry.class(&interface) {
                    load(registry, &interface, files);
                }
            }
            let mut current = Some(Arc::new(class.clone()));
            while let Some(c) = current {
                if let Some(file) = &c.file {
                    files.push(file.as_bytes().to_vec());
                }
                for trait_ in &c.traits {
                    if let Some(t) = registry.class(trait_) {
                        load(registry, &t, files);
                    }
                }
                current = c.parent.as_deref().and_then(|p| registry.class(p));
            }
        }
        let mut files = Vec::new();
        load(&self.classes, class, &mut files);
        ReflectedClass {
            name: class.name.clone(),
            files,
            hash: String::new(),
        }
    }

    /// `inVendors($path)`: whether `path` (a file: its directory) is in
    /// one of Composer's vendor directories. The packages of such a
    /// directory are tracked by its `composer/installed.json`.
    fn in_vendors(&mut self, path: &str) -> bool {
        let path = path.as_bytes();
        let dir = if symfony_finder::fs::is_file(path) {
            php2rs_compatibility_tools::value::path::dirname(path)
        } else {
            path.to_vec()
        };
        let dir = symfony_finder::fs::realpath(&dir).unwrap_or(dir);
        let vendor = self.classes.vendors().iter().find(|vendor| {
            let vendor = vendor.as_bytes();
            dir.starts_with(vendor) && dir.get(vendor.len()) == Some(&b'/')
        });
        let Some(vendor) = vendor else {
            return false;
        };
        let installed = format!("{vendor}/composer/installed.json");
        if self.track_resources
            && !self.resources.contains_key(&installed)
            && let Ok(resource) = FileResource::new(installed.as_bytes())
        {
            self.resources.insert(installed, Arc::new(resource));
        }
        true
    }

    /// `ContainerBuilder::willBeAvailable($package, $class,
    /// $parentPackages)`, on this container's class registry: see
    /// [`will_be_available`].
    pub fn will_be_available(&self, package: &str, class: &str, parent_packages: &[&str]) -> bool {
        will_be_available(&self.classes, package, class, parent_packages)
    }

    /// `fileExists($path, $trackContents)`.
    pub fn file_exists(&mut self, path: &str, track_contents: &TrackContents) -> Result<bool> {
        let exists = path_exists(path);
        if !self.track_resources || self.in_vendors(path) {
            return Ok(exists);
        }
        if !exists {
            self.add_resource(Arc::new(FileExistenceResource::new(path.as_bytes())));
            return Ok(false);
        }
        if symfony_finder::fs::is_dir(path.as_bytes()) {
            if track_contents.is_truthy() {
                let pattern = match track_contents {
                    TrackContents::Pattern(p) => Some(p.as_bytes()),
                    _ => None,
                };
                let resource = DirectoryResource::new(path.as_bytes(), pattern)
                    .map_err(|e| config_error(&e))?;
                self.add_resource(Arc::new(resource));
            } else {
                let resource =
                    GlobResource::new(path.as_bytes(), b"/*", false, false, PhpArray::new())
                        .map_err(|e| config_error(&e))?;
                self.add_resource(Arc::new(resource));
            }
        } else if track_contents.is_truthy() {
            let resource = FileResource::new(path.as_bytes()).map_err(|e| config_error(&e))?;
            self.add_resource(Arc::new(resource));
        }
        Ok(true)
    }

    // ----- extensions and passes -----

    /// `loadFromExtension($extension, $values)`.
    pub fn load_from_extension(
        &mut self,
        extension: &str,
        values: Option<PhpArray>,
    ) -> Result<&mut Self> {
        self.append_extension_value(extension, Value::Array(values.unwrap_or_default()))?;
        Ok(self)
    }

    /// `loadFromExtension()` with a config that can be any value the
    /// configuration tree accepts at its root: what `FileLoader` and
    /// `ContainerConfigurator` do with `setExtensionConfig()`.
    pub(crate) fn append_extension_value(&mut self, extension: &str, config: Value) -> Result<()> {
        if self.compiled {
            return Err(Error::bad_method_call(
                "Cannot load from an extension on a compiled container.",
            ));
        }
        let namespace = self.get_extension(extension)?.get_alias();
        let rank = self.next_extension_config_rank();
        self.extension_configs
            .get_or_insert_with(&namespace, Vec::new)
            .push((rank, config));
        Ok(())
    }

    /// `++$this->lastExtensionConfigRank`.
    fn next_extension_config_rank(&mut self) -> i64 {
        self.last_extension_config_rank += 1;
        self.last_extension_config_rank
    }

    /// `addCompilerPass($pass, $type, $priority)`.
    pub fn add_compiler_pass(
        &mut self,
        pass: Pass,
        type_: PassType,
        priority: i64,
    ) -> Result<&mut Self> {
        let class = pass.class();
        if let Some(extension_class) = &self.merge_extension_class {
            return Err(Error::logic(format!(
                "You cannot add compiler pass \"{class}\" from extension \"{extension_class}\". Compiler passes must be registered before the container is compiled."
            )));
        }
        self.compiler.add_pass(pass, type_, priority);
        self.add_object_resource(&class)?;
        Ok(self)
    }

    /// `getCompilerPassConfig()`.
    pub fn get_compiler_pass_config(&mut self) -> &mut PassConfig {
        self.compiler.get_pass_config_mut()
    }

    /// `getCompiler()`.
    pub fn get_compiler(&mut self) -> &mut Compiler {
        &mut self.compiler
    }

    // ----- services -----

    /// `set($id, $service)`: `None` unsets it.
    pub fn set(&mut self, id: &str, service: Option<Value>) -> Result<()> {
        if self.compiled
            && let Some(definition) = self.definitions.get(id)
            && !definition.is_synthetic()
        {
            // setting a synthetic service on a compiled container is alright
            return Err(Error::bad_method_call(format!(
                "Setting service \"{id}\" for an unknown or non-synthetic service definition on a compiled container is not allowed."
            )));
        }
        self.definitions.remove(id);
        self.alias_definitions.remove(id);
        self.removed_ids.remove(id);

        // Container::set()
        if id == "service_container" {
            return Err(Error::invalid_argument(
                "You cannot set service \"service_container\".",
            ));
        }
        match service {
            None => {
                self.services.remove(id);
            }
            Some(service) => {
                self.services.insert(id, service);
            }
        }
        Ok(())
    }

    /// `removeDefinition($id)`.
    pub fn remove_definition(&mut self, id: &str) {
        if self.definitions.remove(id).is_some() && !is_dotted(id) {
            self.removed_ids.insert(id, true);
        }
    }

    /// `has($id)`: of a private service, `false` when the builder runs as
    /// the dumped container ([`Self::run_as_dumped_container`]), which has
    /// no method for it.
    pub fn has(&self, id: &str) -> bool {
        if self.dumped && self.removed_ids.contains_key(id) {
            return false;
        }
        self.knows(id)
    }

    /// Whether the builder has the service, private or not: what the
    /// references of the definitions it builds can name.
    pub(crate) fn knows(&self, id: &str) -> bool {
        self.definitions.contains_key(id)
            || self.alias_definitions.contains_key(id)
            || self.container_has(id)
    }

    /// `get($id, $invalidBehavior)`.
    pub fn get(&mut self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        if self.compiled && self.removed_ids.contains_key(id) {
            return if invalid_behavior.as_int() <= InvalidBehavior::Exception.as_int() {
                self.container_get(id, InvalidBehavior::Exception)
            } else {
                Ok(None)
            };
        }
        self.do_get(id, invalid_behavior, None, false)
    }

    fn do_get(
        &mut self,
        id: &str,
        invalid_behavior: InvalidBehavior,
        inline_services: Option<&mut InlineServices>,
        is_constructor_argument: bool,
    ) -> Result<Option<Value>> {
        let mut fresh = InlineServices::new();
        let (inline_services, is_constructor_argument) = match inline_services {
            Some(inline) => (inline, is_constructor_argument),
            None => (&mut fresh, true),
        };
        if let Some(service) = inline_services.get(id) {
            // another creation of this call made it: it may hold a handle
            crate::container_link::mark_handle();
            return Ok(Some(service));
        }
        let found = if invalid_behavior == InvalidBehavior::IgnoreUninitialized {
            match self.privates.get(id) {
                Some(service) => Ok(Some(service)),
                None => self.container_get(id, invalid_behavior),
            }
        } else {
            match self.privates.get(id) {
                Some(service) => Ok(Some(service)),
                None => self.container_get(id, InvalidBehavior::Null),
            }
        };
        match found {
            Ok(Some(service)) => return Ok(Some(service)),
            Ok(None) if invalid_behavior == InvalidBehavior::IgnoreUninitialized => {
                return Ok(None);
            }
            Ok(None) => {}
            Err(e) if e.is(&ErrorKind::ServiceCircularReference) && !is_constructor_argument => {}
            Err(e) => return Err(e),
        }

        if !self.definitions.contains_key(id)
            && let Some(alias) = self.alias_definitions.get(id).cloned()
        {
            if let Some(deprecation) = alias.deprecation(id) {
                trigger_deprecation(
                    deprecation.package.as_bytes(),
                    deprecation.version.as_bytes(),
                    deprecation.message.as_bytes(),
                );
            }
            return self.do_get(
                &alias.id(),
                invalid_behavior,
                Some(inline_services),
                is_constructor_argument,
            );
        }

        let definition = match self.get_definition(id) {
            Ok(definition) => definition,
            Err(e) => {
                if invalid_behavior.as_int() > InvalidBehavior::Exception.as_int() {
                    return Ok(None);
                }
                return Err(e);
            }
        };

        if definition.has_errors()
            && let Some(first) = definition.errors().into_iter().next()
        {
            return Err(Error::runtime(first));
        }

        if is_constructor_argument {
            self.loading.push(id.to_string());
        }
        let (result, creation) = crate::container_link::creating(|| {
            self.create_service(
                &definition,
                inline_services,
                is_constructor_argument,
                Some(id),
            )
        });
        // `result` holds the service
        drop(self.services.settle(&creation));
        drop(self.privates.settle(&creation));
        if is_constructor_argument && let Some(at) = self.loading.iter().rposition(|l| l == id) {
            self.loading.remove(at);
        }
        result.map(Some)
    }

    /// The builder as it is shared, for the `RewindableGenerator`s and
    /// `ServiceLocator`s `resolveServices()` creates to resolve through
    /// later. Without it, resolving those arguments is refused.
    pub fn set_shared(&mut self, shared: std::sync::Weak<std::sync::Mutex<Self>>) {
        self.this = None;
        self.shared = Some(Shared::new(shared));
    }

    /// What a service holds to call this builder back later, while it is
    /// shared.
    fn handle(&self) -> Option<ContainerHandle<std::sync::Mutex<Self>>> {
        self.shared.as_ref().map(Shared::handle)
    }

    /// `resolveServices($value)`.
    pub fn resolve_services(&mut self, value: &Value) -> Result<Value> {
        let mut inline = InlineServices::new();
        self.do_resolve_services(value, &mut inline, false)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn do_resolve_services(
        &mut self,
        value: &Value,
        inline_services: &mut InlineServices,
        is_constructor_argument: bool,
    ) -> Result<Value> {
        if let Value::Array(array) = value {
            let mut out = array.clone();
            for (k, v) in array.iter() {
                let resolved =
                    self.do_resolve_services(v, inline_services, is_constructor_argument)?;
                out.insert(k.clone(), resolved);
            }
            return Ok(Value::Array(out));
        }
        if let Some(closure) = ServiceClosureArgument::from_value(value) {
            let Some(shared) = self.handle() else {
                return Err(object_creation_error(
                    "Resolving a ServiceClosureArgument (a closure) of a builder that is not shared",
                ));
            };
            let reference = closure
                .values()
                .values()
                .next()
                .cloned()
                .unwrap_or_default();
            return Ok(lazy::service_closure(shared, reference));
        }
        if let Some(argument) = EnvClosureArgument::from_value(value) {
            let Some(shared) = self.handle() else {
                return Err(object_creation_error(
                    "Resolving an EnvClosureArgument (an EnvClosure) of a builder that is not shared",
                ));
            };
            return Ok(lazy::env_closure(
                shared,
                argument.value().to_owned(),
                argument.default_value().clone(),
                argument.is_stringable(),
            ));
        }
        if let Some(iterator) = IteratorArgument::from_value(value) {
            let Some(shared) = self.handle() else {
                return Err(object_creation_error(
                    "Resolving an IteratorArgument (a RewindableGenerator) of a builder that is not shared",
                ));
            };
            // A builder that its services keep cannot empty a captured
            // array when it is dropped: the generator gets one of its own.
            let inline_services = if self.services.outlives() {
                InlineServices::new()
            } else {
                self.captured_inline_services.add(inline_services);
                inline_services.clone()
            };
            return Ok(lazy::rewindable_generator(
                shared,
                &iterator.values(),
                inline_services,
            ));
        }
        if let Some(locator) = ServiceLocatorArgument::from_value(value) {
            let Some(shared) = self.handle() else {
                return Err(object_creation_error(
                    "Resolving a ServiceLocatorArgument (a ServiceLocator) of a builder that is not shared",
                ));
            };
            return Ok(lazy::service_locator(shared, &locator.values()));
        }
        if let Some(argument) = TaggedClassMapArgument::from_value(value) {
            return Ok(Value::Array(argument.values()));
        }
        if let Some(argument) = LazyProxyArgument::from_value(value) {
            let reference = argument.service();
            if let Some(resolved) = argument.resolved_reference() {
                return self.do_resolve_services(
                    &Value::from(resolved),
                    inline_services,
                    is_constructor_argument,
                );
            }
            return match ResolveLazyProxyPass::create_proxy_definition(
                self,
                &reference,
                &argument.interfaces(),
                None,
            )? {
                Some(definition) => {
                    definition.set_shared(false);
                    self.create_service(
                        &definition,
                        inline_services,
                        is_constructor_argument,
                        Some(&format!(".lazy.{}", reference.id())),
                    )
                }
                None => self.do_resolve_services(
                    &Value::from(reference),
                    inline_services,
                    is_constructor_argument,
                ),
            };
        }
        if let Some(reference) = Reference::from_value(value) {
            return Ok(self
                .do_get(
                    reference.id(),
                    reference.invalid_behavior(),
                    Some(inline_services),
                    is_constructor_argument,
                )?
                .unwrap_or_default());
        }
        if let Some(definition) = Definition::from_value(value) {
            return self.create_service(
                &definition,
                inline_services,
                is_constructor_argument,
                None,
            );
        }
        if let Some(parameter) = Parameter::from_value(value) {
            return self.get_parameter(parameter.id());
        }
        if let Some(expression) = crate::dumper::expression_text(value) {
            return self.evaluate_expression(expression, None);
        }
        if let Some(argument) = AbstractArgument::from_value(value) {
            return Err(Error::runtime(argument.text_with_context()));
        }
        Ok(value.clone())
    }

    /// `addExpressionLanguageProvider($provider)`.
    pub fn add_expression_language_provider(
        &mut self,
        provider: crate::expression_language::Provider,
    ) {
        self.expression_language_providers.push(provider);
    }

    /// `getExpressionLanguageProviders()`.
    pub fn get_expression_language_providers(&self) -> &[crate::expression_language::Provider] {
        &self.expression_language_providers
    }

    /// `getExpressionLanguage()`: its `getEnv` closure is the
    /// `container` variable's `getEnv()`.
    fn get_expression_language(
        &mut self,
    ) -> Result<Arc<symfony_expression_language::ExpressionLanguage>> {
        if let Some(language) = &self.expression_language {
            return Ok(Arc::clone(language));
        }
        let get_env: crate::expression_language_provider::GetEnv =
            Arc::new(|variables: &PhpArray, name: &Value| {
                let container = variables
                    .get(&Key::from("container"))
                    .cloned()
                    .unwrap_or_default();
                crate::service_object::call_method(&container, "getEnv", std::slice::from_ref(name))
            });
        let language = Arc::new(crate::expression_language::new(
            None,
            &self.expression_language_providers,
            None,
            Some(get_env),
        )?);
        self.expression_language = Some(Arc::clone(&language));
        Ok(language)
    }

    /// `$this->getExpressionLanguage()->evaluate($expression, ['container'
    /// => $this, 'args' => $args])` (`args` only when given). The
    /// expression calls the builder back through `container` and `args`:
    /// a shared builder is parked meanwhile, another one moves behind a
    /// lock of its own and comes back after.
    pub(crate) fn evaluate_expression(
        &mut self,
        expression: PhpString,
        locator: Option<&PhpArray>,
    ) -> Result<Value> {
        let language = self.get_expression_language()?;
        let result = if let Some(shared) = self.shared.as_ref().map(Shared::unmarked_handle) {
            let container = crate::container_link::unmarked(|| self.this()).unwrap_or_default();
            let args = locator.map(|locator| lazy::service_locator(shared, locator));
            let holders = || holders_of(&container) + args.as_ref().map_or(0, holders_of);
            let before = holders();
            let values = expression_values(container.clone(), args.clone());
            let result = self.parked(|| language.evaluate(expression, &values));
            drop(values);
            // The service being created holds the builder only when the
            // expression kept one of the two.
            if holders() > before {
                crate::container_link::mark_handle();
            }
            result
        } else {
            let builder = Arc::new(std::sync::Mutex::new(std::mem::take(self)));
            let shared = Shared::new(Arc::downgrade(&builder));
            let values = expression_values(
                Value::Object(lazy::container(shared.unmarked_handle())),
                locator.map(|locator| lazy::service_locator(shared.unmarked_handle(), locator)),
            );
            let result = language.evaluate(expression, &values);
            *self = std::mem::take(
                &mut *builder
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
            drop(builder);
            // a handle the expression kept has no builder from now on
            drop(shared.let_go());
            result
        };
        result.map_err(|e| crate::expression_language_provider::from_expression_error(&e))
    }

    /// `merge($container)`.
    pub fn merge(&mut self, container: &Self) -> Result<()> {
        if self.compiled {
            return Err(Error::bad_method_call(
                "Cannot merge on a compiled container.",
            ));
        }
        for (id, definition) in container.get_definitions().iter() {
            if !definition.has_tag("container.excluded") || !self.has(id) {
                self.set_definition(id, definition.clone())?;
            }
        }
        let aliases: Vec<(String, AliasTarget)> = container
            .get_aliases()
            .iter()
            .map(|(id, alias)| (id.to_string(), AliasTarget::Alias(alias.clone())))
            .collect();
        self.add_aliases(aliases)?;
        let other_bag = container.get_parameter_bag();
        self.parameter_bag.add(other_bag.all())?;
        for (name, deprecated) in other_bag.all_deprecated() {
            self.parameter_bag.deprecate(
                name,
                &deprecated.package,
                &deprecated.version,
                Some(&deprecated.message),
            )?;
        }
        for (name, message) in other_bag.all_non_empty() {
            self.parameter_bag.cannot_be_empty(name, message)?;
        }

        if self.track_resources {
            for resource in container.get_resources() {
                self.add_resource(resource);
            }
        }

        let names: Vec<String> = self.extensions.keys().map(String::from).collect();
        for name in names {
            let other = container
                .extension_configs
                .get(&name)
                .cloned()
                .unwrap_or_default();
            for (_, config) in other {
                let rank = self.next_extension_config_rank();
                self.extension_configs
                    .get_or_insert_with(&name, Vec::new)
                    .push((rank, config));
            }
        }

        let env_placeholders =
            if self.parameter_bag.is_env_placeholder() && other_bag.is_env_placeholder() {
                let placeholders = other_bag.get_env_placeholders();
                self.parameter_bag.merge_env_placeholders(other_bag);
                placeholders
            } else {
                EnvPlaceholderMap::new()
            };

        for (env, count) in container.env_counters.iter() {
            if *count == 0 && !env_placeholders.contains_key(env) {
                continue;
            }
            *self.env_counters.get_or_insert_with(env, || 0) += count;
        }
        for env in &container.inlined_env_vars {
            push_unique(&mut self.inlined_env_vars, env);
        }

        for (interface, child_definition) in container.get_autoconfigured_instanceof().iter() {
            if self.autoconfigured_instanceof.contains_key(interface) {
                return Err(Error::invalid_argument(format!(
                    "\"{interface}\" has already been autoconfigured and merge() does not support merging autoconfiguration for the same class/interface."
                )));
            }
            self.autoconfigured_instanceof
                .insert(interface, child_definition.clone());
        }

        for (attribute, configurators) in container.get_attribute_autoconfigurators().iter() {
            self.autoconfigured_attributes
                .get_or_insert_with(attribute, Vec::new)
                .extend(configurators.iter().cloned());
        }
        for (key, reflector) in &container.attribute_configurator_reflectors {
            self.attribute_configurator_reflectors
                .entry(*key)
                .or_insert_with(|| reflector.clone());
        }
        Ok(())
    }

    /// `getExtensionConfig($name)` (an unknown name gets an empty list).
    /// A config is usually an array, but it can be any value the
    /// configuration tree of the extension accepts at its root.
    pub fn get_extension_config(&mut self, name: &str) -> Vec<Value> {
        self.extension_configs
            .get_or_insert_with(name, Vec::new)
            .iter()
            .map(|(_, config)| config.clone())
            .collect()
    }

    /// `prependExtensionConfig($name, $config)`.
    pub fn prepend_extension_config(&mut self, name: &str, config: PhpArray) {
        self.prepend_extension_value(name, Value::Array(config));
    }

    /// `prependExtensionConfig()` with a config that can be any value the
    /// configuration tree accepts at its root: what `FileLoader` and
    /// `ContainerConfigurator` do with `setExtensionConfig()`.
    pub(crate) fn prepend_extension_value(&mut self, name: &str, config: Value) {
        let rank = -self.next_extension_config_rank();
        self.extension_configs
            .get_or_insert_with(name, Vec::new)
            .insert(0, (rank, config));
    }

    /// `setExtensionConfig($name, $configs)`: replaces the configs of the
    /// extension. The config at each index is considered loaded where the
    /// previous config at that index was.
    pub fn set_extension_config(&mut self, name: &str, configs: Vec<Value>) {
        let ranks: Vec<i64> = self
            .extension_configs
            .get(name)
            .map_or_default(|configs| configs.iter().map(|(rank, _)| *rank).collect());
        let configs = configs
            .into_iter()
            .enumerate()
            .map(|(i, config)| {
                let rank = match ranks.get(i) {
                    Some(rank) => *rank,
                    None => self.next_extension_config_rank(),
                };
                (rank, config)
            })
            .collect();
        self.extension_configs.insert(name, configs);
    }

    /// `forwardExtensionConfig($from, $index, $to, $config)`: adds a
    /// config to the configs of an extension, at the place of a config of
    /// another extension in the load order.
    pub(crate) fn forward_extension_config(
        &mut self,
        from: &str,
        index: usize,
        to: &str,
        config: Value,
    ) {
        let rank = self
            .extension_configs
            .get(from)
            .and_then(|configs| configs.get(index))
            .map(|(rank, _)| *rank);
        let rank = match rank {
            Some(rank) => rank,
            None => self.next_extension_config_rank(),
        };
        let configs = self.extension_configs.get_or_insert_with(to, Vec::new);
        let at = configs
            .iter()
            .rposition(|(r, _)| *r <= rank)
            .map_or(0, |i| i + 1);
        configs.insert(at, (rank, config));
    }

    /// `deprecateParameter($name, $package, $version, $message)`;
    /// upstream's default message when `None`.
    pub fn deprecate_parameter(
        &mut self,
        name: &str,
        package: &str,
        version: &str,
        message: Option<&str>,
    ) -> Result<()> {
        self.parameter_bag
            .deprecate(name, package, version, message)
    }

    /// `parameterCannotBeEmpty($name, $message)`.
    pub fn parameter_cannot_be_empty(&mut self, name: &str, message: &str) -> Result<()> {
        self.parameter_bag.cannot_be_empty(name, message)
    }

    /// `compile($resolveEnvPlaceholders)`.
    pub fn compile(&mut self, resolve_env_placeholders: bool) -> Result<()> {
        if let Some(extension_class) = &self.merge_extension_class {
            return Err(Error::logic(format!(
                "Cannot compile the container in extension \"{extension_class}\"."
            )));
        }
        if self.track_resources {
            for pass in self.compiler.get_pass_config().get_passes() {
                self.add_object_resource(&pass.class())?;
            }
        }
        if resolve_env_placeholders && self.parameter_bag.is_env_placeholder() {
            self.compiler.add_pass(
                Pass::new(ResolveEnvPlaceholdersPass::default()),
                PassType::AfterRemoving,
                -1000,
            );
        }

        let passes = self.compiler.get_pass_config().get_passes();
        let result = Compiler::run(&passes, self);
        self.compiler.get_service_reference_graph_mut().clear();
        result?;

        if self.track_resources {
            let lazy: Vec<Option<String>> = self
                .definitions
                .values()
                .filter(|d| d.is_lazy())
                .map(Definition::class)
                .collect();
            for class in lazy {
                self.get_reflection_class(class.as_deref(), true)?;
            }
        }

        self.extension_configs.clear();

        if self.parameter_bag.is_env_placeholder() {
            let env_placeholders = self.parameter_bag.get_env_placeholders();
            if resolve_env_placeholders {
                let escaped = escape_parameters(self.parameter_bag.all());
                let resolved = self.resolve_env_placeholders(
                    Value::Array(escaped),
                    &EnvFormat::Resolve,
                    None,
                )?;
                let parameters = match resolved {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                self.parameter_bag = ParameterBag::new(&parameters)?;
            }
            self.env_placeholders = env_placeholders;
        }

        // Container::compile()
        self.parameter_bag.resolve()?;
        self.parameter_bag = ParameterBag::frozen(
            self.parameter_bag.all().clone(),
            self.parameter_bag.all_deprecated().to_vec(),
            self.parameter_bag.all_non_empty().to_vec(),
        );
        self.compiled = true;

        let mut removed = Vec::new();
        for (id, definition) in self.definitions.iter() {
            if !is_dotted(id) && definition.is_private() {
                removed.push(id.to_string());
            }
        }
        for (id, alias) in self.alias_definitions.iter() {
            if !self.definitions.contains_key(id) && !is_dotted(id) && alias.is_private() {
                removed.push(id.to_string());
            }
        }
        for id in removed {
            self.removed_ids.insert(id, true);
        }
        Ok(())
    }

    /// `getServiceIds()`.
    pub fn get_service_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        for id in self
            .definitions
            .keys()
            .chain(self.alias_definitions.keys())
            .chain(std::iter::once("service_container"))
            .chain(self.services.keys())
        {
            push_unique(&mut ids, id);
        }
        ids
    }

    /// `getRemovedIds()`.
    pub fn get_removed_ids(&self) -> &IdMap<bool> {
        &self.removed_ids
    }

    // ----- aliases -----

    /// `addAliases($aliases)`.
    pub fn add_aliases<I, T>(&mut self, aliases: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, T)>,
        T: Into<AliasTarget>,
    {
        for (alias, id) in aliases {
            self.set_alias(&alias, id)?;
        }
        Ok(())
    }

    /// `setAliases($aliases)`.
    pub fn set_aliases<I, T>(&mut self, aliases: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, T)>,
        T: Into<AliasTarget>,
    {
        self.alias_definitions.clear();
        self.add_aliases(aliases)
    }

    /// `setAlias($alias, $id)`.
    pub fn set_alias(&mut self, alias: &str, id: impl Into<AliasTarget>) -> Result<Alias> {
        if is_invalid_id(alias) {
            return Err(Error::invalid_argument(format!(
                "Invalid alias id: \"{alias}\"."
            )));
        }
        let id = match id.into() {
            AliasTarget::Id(id) => Alias::new(id, false),
            AliasTarget::Alias(alias) => alias,
        };
        if alias == id.id() {
            return Err(Error::invalid_argument(format!(
                "An alias cannot reference itself, got a circular reference on \"{alias}\"."
            )));
        }
        self.definitions.remove(alias);
        self.removed_ids.remove(alias);
        self.alias_definitions.insert(alias, id.clone());
        Ok(id)
    }

    /// `removeAlias($alias)`.
    pub fn remove_alias(&mut self, alias: &str) {
        if self.alias_definitions.remove(alias).is_some() && !is_dotted(alias) {
            self.removed_ids.insert(alias, true);
        }
    }

    /// `hasAlias($id)`.
    pub fn has_alias(&self, id: &str) -> bool {
        self.alias_definitions.contains_key(id)
    }

    /// `getAliases()`.
    pub fn get_aliases(&self) -> &IdMap<Alias> {
        &self.alias_definitions
    }

    /// `getAlias($id)`.
    pub fn get_alias(&self, id: &str) -> Result<Alias> {
        self.alias_definitions.get(id).cloned().ok_or_else(|| {
            Error::invalid_argument(format!("The service alias \"{id}\" does not exist."))
        })
    }

    // ----- definitions -----

    /// `register($id, $class)`.
    pub fn register(&mut self, id: &str, class: Option<&str>) -> Result<Definition> {
        self.set_definition(id, Definition::new(class, PhpArray::new()))
    }

    /// `registerChild($id, $parent)`.
    pub fn register_child(&mut self, id: &str, parent: &str) -> Result<Definition> {
        self.set_definition(id, Definition::child(parent))
    }

    /// `autowire($id, $class)`.
    pub fn autowire(&mut self, id: &str, class: Option<&str>) -> Result<Definition> {
        let definition = Definition::new(class, PhpArray::new());
        definition.set_autowired(true);
        self.set_definition(id, definition)
    }

    /// `addDefinitions($definitions)`.
    pub fn add_definitions<I>(&mut self, definitions: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, Definition)>,
    {
        for (id, definition) in definitions {
            self.set_definition(&id, definition)?;
        }
        Ok(())
    }

    /// `setDefinitions($definitions)`.
    pub fn set_definitions<I>(&mut self, definitions: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, Definition)>,
    {
        self.definitions.clear();
        self.add_definitions(definitions)
    }

    /// `getDefinitions()`.
    pub fn get_definitions(&self) -> &IdMap<Definition> {
        &self.definitions
    }

    /// `setDefinition($id, $definition)`.
    pub fn set_definition(&mut self, id: &str, definition: Definition) -> Result<Definition> {
        if self.compiled {
            return Err(Error::bad_method_call(
                "Adding definition to a compiled container is not allowed.",
            ));
        }
        if is_invalid_id(id) {
            return Err(Error::invalid_argument(format!(
                "Invalid service id: \"{id}\"."
            )));
        }
        self.alias_definitions.remove(id);
        self.removed_ids.remove(id);
        self.definitions.insert(id, definition.clone());
        Ok(definition)
    }

    /// `hasDefinition($id)`.
    pub fn has_definition(&self, id: &str) -> bool {
        self.definitions.contains_key(id)
    }

    /// `getDefinition($id)`.
    pub fn get_definition(&self, id: &str) -> Result<Definition> {
        self.definitions
            .get(id)
            .cloned()
            .ok_or_else(|| Error::service_not_found(id, None, Vec::new(), None))
    }

    /// `findDefinition($id)`: through aliases, failing on a cycle.
    pub fn find_definition(&self, id: &str) -> Result<Definition> {
        let mut id = id.to_string();
        let mut seen: Vec<String> = Vec::new();
        while let Some(alias) = self.alias_definitions.get(&id) {
            id = alias.id();
            if let Some(at) = seen.iter().position(|s| *s == id) {
                let mut path = seen[at..].to_vec();
                path.push(id.clone());
                return Err(Error::service_circular_reference(id, path));
            }
            seen.push(id.clone());
        }
        self.get_definition(&id)
    }

    // ----- tags -----

    /// `findTaggedServiceIds($name, $throwOnAbstract)`.
    pub fn find_tagged_service_ids(
        &mut self,
        name: &str,
        throw_on_abstract: bool,
    ) -> Result<IdMap<PhpArray>> {
        self.used_tags.push(name.to_string());
        let mut tags = IdMap::new();
        for (id, definition) in self.definitions.iter() {
            if definition.has_tag(name) && !definition.has_tag("container.excluded") {
                if throw_on_abstract && definition.is_abstract() {
                    return Err(Error::invalid_argument(format!(
                        "The service \"{id}\" tagged \"{name}\" must not be abstract."
                    )));
                }
                tags.insert(id, definition.tag(name));
            }
        }
        Ok(tags)
    }

    /// `findTaggedResourceIds($tagName, $throwOnAbstract)`.
    pub fn find_tagged_resource_ids(
        &mut self,
        tag_name: &str,
        throw_on_abstract: bool,
    ) -> Result<IdMap<PhpArray>> {
        self.used_tags.push(tag_name.to_string());
        let mut tags = IdMap::new();
        let definitions: Vec<(String, Definition)> = self
            .definitions
            .iter()
            .map(|(id, d)| (id.to_string(), d.clone()))
            .collect();
        for (id, definition) in definitions {
            if !definition.has_tag(tag_name) {
                continue;
            }
            if !definition.has_tag("container.excluded") {
                return Err(Error::invalid_argument(format!(
                    "The resource \"{id}\" tagged \"{tag_name}\" is missing the \"container.excluded\" tag; did you mean to use \"resource_tags\" instead of \"tags\"?"
                )));
            }
            let class = match definition.class() {
                Some(class) => self.parameter_bag.resolve_value(&Value::from(class), &[])?,
                None => Value::Null,
            };
            let class_name = class
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned());
            if class.is_truthy() && throw_on_abstract && definition.is_abstract() {
                let r = self.get_reflection_class(class_name.as_deref(), false)?;
                if r.is_some_and(|r| r.is_abstract || r.is_interface()) {
                    // an abstract class or interface matches autoconfiguration rules on behalf
                    // of its subtypes but is not a resource itself: skip it, don't throw
                    continue;
                }
            }
            if !class.is_truthy() || throw_on_abstract && definition.is_abstract() {
                return Err(Error::invalid_argument(format!(
                    "The resource \"{id}\" tagged \"{tag_name}\" must have a class and not be abstract."
                )));
            }
            if definition.class() != class_name {
                definition.set_class(class_name.as_deref());
            }
            tags.insert(id, definition.tag(tag_name));
        }
        Ok(tags)
    }

    /// `findTags()`.
    pub fn find_tags(&self) -> Vec<String> {
        let mut tags = Vec::new();
        for definition in self.definitions.values() {
            for key in definition.tags().keys() {
                push_unique(&mut tags, &String::from_utf8_lossy(&key.bytes()));
            }
        }
        tags
    }

    /// `findUnusedTags()`.
    pub fn find_unused_tags(&self) -> Vec<String> {
        self.find_tags()
            .into_iter()
            .filter(|t| !self.used_tags.contains(t))
            .collect()
    }

    // ----- autoconfiguration -----

    /// `registerForAutoconfiguration($interface)`: the same
    /// `ChildDefinition('')` on each call.
    pub fn register_for_autoconfiguration(&mut self, interface: &str) -> Definition {
        self.autoconfigured_instanceof
            .get_or_insert_with(interface, || Definition::child(""))
            .clone()
    }

    /// `registerAttributeForAutoconfiguration($attributeClass,
    /// $configurator)`.
    pub fn register_attribute_for_autoconfiguration(
        &mut self,
        attribute_class: &str,
        configurator: AttributeConfigurator,
    ) {
        self.autoconfigured_attributes
            .get_or_insert_with(attribute_class, Vec::new)
            .push(configurator);
    }

    /// `registerAliasForArgument($id, $type, $name, $target)`.
    pub fn register_alias_for_argument(
        &mut self,
        id: &str,
        type_: &str,
        name: Option<&str>,
        target: Option<&str>,
    ) -> Result<Alias> {
        let name = name.unwrap_or(id);
        let parsed_name = target_parsed_name(name);
        let target = target.unwrap_or(name);

        if !parsed_name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f)
        {
            let for_service = if id == name {
                id.to_string()
            } else {
                format!(" for service \"{id}\"")
            };
            let format = format!(
                "Invalid argument name \"%s\"{for_service}: the first character must be a letter."
            );
            let message = symfony_config::php::sprintf(format.as_bytes(), &[Value::from(name)])
                .map_err(|e| config_error(&e))?;
            return Err(Error::invalid_argument(
                String::from_utf8_lossy(&message).into_owned(),
            ));
        }

        if parsed_name != target {
            self.set_alias(&format!(".{type_} ${target}"), id)?;
        }
        self.set_alias(&format!("{type_} ${parsed_name}"), id)
    }

    /// `getAutoconfiguredInstanceof()`.
    pub fn get_autoconfigured_instanceof(&self) -> &IdMap<Definition> {
        &self.autoconfigured_instanceof
    }

    /// `getAttributeAutoconfigurators()`.
    pub fn get_attribute_autoconfigurators(&self) -> &IdMap<Vec<AttributeConfigurator>> {
        &self.autoconfigured_attributes
    }

    /// `registerAttributeForAutoconfiguration()` for a configurator with a
    /// third parameter, which upstream reflects.
    pub fn register_attribute_for_autoconfiguration_with_reflector(
        &mut self,
        attribute_class: &str,
        configurator: AttributeConfigurator,
        reflector: AttributeConfiguratorReflector,
    ) {
        self.attribute_configurator_reflectors
            .insert(configurator_key(&configurator), reflector);
        self.register_attribute_for_autoconfiguration(attribute_class, configurator);
    }

    /// The third parameter of a registered attribute configurator.
    pub fn attribute_configurator_reflector(
        &self,
        configurator: &AttributeConfigurator,
    ) -> AttributeConfiguratorReflector {
        self.attribute_configurator_reflectors
            .get(&configurator_key(configurator))
            .cloned()
            .unwrap_or_default()
    }

    // ----- env vars -----

    /// `resolveEnvPlaceholders($value, $format, $usedEnvs)`: env
    /// placeholders in strings, and in array keys and values, replaced
    /// as `format` says. The env vars found are added to `used_envs`.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    pub fn resolve_env_placeholders(
        &mut self,
        mut value: Value,
        format: &EnvFormat,
        mut used_envs: Option<&mut Vec<String>>,
    ) -> Result<Value> {
        if let Some(extension_class) = &self.merge_extension_class
            && *format == EnvFormat::Resolve
            && let Value::String(s) = &value
        {
            // MergeExtensionConfigurationContainerBuilder::resolveEnvPlaceholders()
            let resolved = self.parameter_bag.resolve_value(&value, &[])?;
            if self.parameter_bag.is_env_placeholder() {
                let haystack = match &resolved {
                    Value::String(r) => r.as_bytes().to_ascii_lowercase(),
                    _ => s.as_bytes().to_ascii_lowercase(),
                };
                for (env, placeholders) in self.parameter_bag.get_env_placeholders().iter() {
                    if !env.contains(':') {
                        continue;
                    }
                    for placeholder in placeholders {
                        let needle = placeholder.to_ascii_lowercase();
                        if haystack
                            .windows(needle.len().max(1))
                            .any(|w| w == needle.as_bytes())
                        {
                            return Err(Error::runtime(format!(
                                "Using a cast in \"env({env})\" is incompatible with resolution at compile time in \"{extension_class}\". The logic in the extension should be moved to a compiler pass, or an env parameter with no cast should be used instead."
                            )));
                        }
                    }
                }
            }
            value = resolved;
        }
        let mut value = if *format == EnvFormat::Resolve {
            self.parameter_bag.resolve_value(&value, &[])?
        } else {
            value
        };
        if let Some(definition) = Definition::from_value(&value)
            && let Some(object) = definition.to_value().as_object()
        {
            value = Value::Array(object.properties());
        }

        if let Value::Array(array) = &value {
            let mut result = PhpArray::new();
            for (k, v) in array.iter() {
                let key = match k {
                    Key::Str(s) => {
                        let resolved = self.resolve_env_placeholders(
                            Value::String(s.clone()),
                            format,
                            used_envs.as_deref_mut(),
                        )?;
                        Key::from_value(&resolved).ok_or_else(|| {
                            Error::new(
                                ErrorKind::Other("TypeError".to_string()),
                                format!(
                                    "Cannot access offset of type {} on array",
                                    resolved.debug_type()
                                ),
                            )
                        })?
                    }
                    Key::Int(_) => k.clone(),
                };
                let v =
                    self.resolve_env_placeholders(v.clone(), format, used_envs.as_deref_mut())?;
                result.insert(key, v);
            }
            return Ok(Value::Array(result));
        }

        let Value::String(text) = &value else {
            return Ok(value);
        };
        if text.len() < 38 || !contains_ignore_case(text.as_bytes(), b"env_") {
            return Ok(value);
        }
        let env_placeholders = if self.parameter_bag.is_env_placeholder() {
            self.parameter_bag.get_env_placeholders()
        } else {
            self.env_placeholders.clone()
        };

        let used_placeholders = find_placeholders(text.as_bytes());
        let mut value = value.clone();
        let mut replacements: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        'envs: for (env, placeholders) in env_placeholders.iter() {
            for placeholder in placeholders {
                if !used_placeholders.contains(&placeholder.as_bytes()) {
                    continue;
                }
                let resolved = match format {
                    EnvFormat::Resolve => {
                        let env_value = self.get_env(env)?;
                        escape_value(&env_value)
                    }
                    EnvFormat::Placeholder => sprintf_env(b"%%env(%s)%%", env)?,
                    EnvFormat::Sprintf(f) => sprintf_env(f.as_bytes(), env)?,
                };
                if *format == EnvFormat::Resolve {
                    push_unique(&mut self.inlined_env_vars, env);
                }
                let mut completed = false;
                let current = match &value {
                    Value::String(s) => s.clone(),
                    _ => break 'envs,
                };
                if current.as_bytes() == placeholder.as_bytes() {
                    value = resolved;
                    completed = true;
                } else {
                    let replacement = match &resolved {
                        Value::String(s) => s.clone(),
                        Value::Int(_) | Value::Float(_) => {
                            resolved.to_php_string().unwrap_or_default()
                        }
                        other => {
                            let shown = self.resolve_env_placeholders(
                                Value::String(current),
                                &EnvFormat::Placeholder,
                                None,
                            )?;
                            return Err(Error::runtime(format!(
                                "A string value must be composed of strings and/or numbers, but found parameter \"env({env})\" of type \"{}\" inside string value \"{}\".",
                                other.debug_type(),
                                shown
                                    .to_php_string()
                                    .map_or_default(|s| s.to_string_lossy().into_owned())
                            )));
                        }
                    };
                    if *format == EnvFormat::Resolve {
                        // an empty value can leave another placeholder alone in the string, which is then replaced by its raw value
                        value = Value::String(PhpString::from(replace_ignore_case(
                            current.as_bytes(),
                            placeholder.as_bytes(),
                            replacement.as_bytes(),
                        )));
                    } else {
                        replacements.push((
                            placeholder.to_ascii_lowercase().into_bytes(),
                            replacement.as_bytes().to_vec(),
                        ));
                    }
                }
                if let Some(used) = used_envs.as_deref_mut() {
                    push_unique(used, env);
                }
                *self.env_counters.get_or_insert_with(env, || 0) += 1;
                if completed {
                    break 'envs;
                }
            }
        }
        if !replacements.is_empty()
            && let Value::String(text) = &value
        {
            value = Value::String(PhpString::from(replace_placeholders(
                text.as_bytes(),
                &replacements,
            )));
        }
        Ok(value)
    }

    /// `MergeExtensionConfigurationContainerBuilder::resolveStaticValue()`:
    /// resolves the env vars of `value`, ignoring the restriction that
    /// applies to extensions.
    pub(crate) fn resolve_static_value(
        &mut self,
        value: Value,
        used_envs: &mut Vec<String>,
    ) -> Result<Value> {
        let class = self.merge_extension_class.take();
        let resolved = self.resolve_env_placeholders(value, &EnvFormat::Resolve, Some(used_envs));
        self.merge_extension_class = class;
        resolved
    }

    /// `getInlinedEnvVars()`: the env vars resolved to their value while
    /// building the container.
    pub fn get_inlined_env_vars(&self) -> &[String] {
        &self.inlined_env_vars
    }

    /// Adds the env vars another builder resolved for this one, with
    /// their counters.
    pub(crate) fn add_resolved_envs(&mut self, other: &Self) {
        for env in &other.inlined_env_vars {
            push_unique(&mut self.inlined_env_vars, env);
        }
        for (env, count) in other.env_counters.iter() {
            *self.env_counters.get_or_insert_with(env, || 0) += count;
        }
    }

    /// Not upstream's: `resolveEnvPlaceholders($string)` (format `null`,
    /// each placeholder back to `%env(NAME)%`) on one string, without
    /// counting the env vars it finds (`getEnvCounters()`), so that a
    /// reader of the compiled container (the Rust emitter) sees the
    /// strings `XmlDumper` writes without changing the container.
    pub fn env_placeholders_to_names(&self, text: &PhpString) -> PhpString {
        if text.len() < 38 || !contains_ignore_case(text.as_bytes(), b"env_") {
            return text.clone();
        }
        let env_placeholders = if self.parameter_bag.is_env_placeholder() {
            self.parameter_bag.get_env_placeholders()
        } else {
            self.env_placeholders.clone()
        };
        let used_placeholders = find_placeholders(text.as_bytes());
        let mut current = text.as_bytes().to_vec();
        for (env, placeholders) in env_placeholders.iter() {
            for placeholder in placeholders {
                if !used_placeholders.contains(&placeholder.as_bytes()) {
                    continue;
                }
                let name = format!("%env({env})%");
                if current == placeholder.as_bytes() {
                    return PhpString::from(name);
                }
                current = replace_ignore_case(&current, placeholder.as_bytes(), name.as_bytes());
            }
        }
        PhpString::from(current)
    }

    /// `value` with its env placeholders back to `%env(NAME)%`.
    fn env_names_in(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.env_placeholders_to_names(text)),
            Value::Array(array) => Value::Array(
                array
                    .iter()
                    .map(|(key, item)| (key.clone(), self.env_names_in(item)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// `getEnvCounters()`: every env var with a placeholder counts, if
    /// only as 0.
    pub fn get_env_counters(&mut self) -> IdMap<i64> {
        self.env_counters = self.env_counters();
        self.env_counters.clone()
    }

    /// The counters `getEnvCounters()` gives, without storing the zero
    /// counts it adds (for readers of a shared builder, such as dumpers).
    pub fn env_counters(&self) -> IdMap<i64> {
        let env_placeholders = if self.parameter_bag.is_env_placeholder() {
            self.parameter_bag.get_env_placeholders()
        } else {
            self.env_placeholders.clone()
        };
        let mut counters = self.env_counters.clone();
        for env in env_placeholders.keys() {
            counters.get_or_insert_with(env, || 0);
        }
        counters
    }

    /// `log($pass, $message)`; `pass_class` is `$pass::class`.
    pub fn log(&mut self, pass_class: &str, message: &str) -> Result<()> {
        let resolved =
            self.resolve_env_placeholders(Value::from(message), &EnvFormat::Placeholder, None)?;
        let message = resolved
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        self.compiler.log(pass_class, &message);
        Ok(())
    }

    /// `getRemovedBindingIds()`.
    pub fn get_removed_binding_ids(&self) -> &[i64] {
        &self.removed_binding_ids
    }

    /// `removeBindings($id)`.
    pub fn remove_bindings(&mut self, id: &str) {
        let Some(definition) = self.definitions.get(id) else {
            return;
        };
        for (_, binding) in definition.bindings().iter() {
            let Some(binding) = BoundArgument::from_value(binding) else {
                continue;
            };
            let binding_id = binding.values().get(&Key::Int(1)).map_or(0, php_int);
            if !self.removed_binding_ids.contains(&binding_id) {
                self.removed_binding_ids.push(binding_id);
            }
        }
    }

    /// `getServiceConditionals($value)`: the ids of the
    /// `IGNORE_ON_INVALID_REFERENCE` references in a value.
    pub fn get_service_conditionals(value: &Value) -> Vec<String> {
        conditionals(value, InvalidBehavior::Ignore)
    }

    /// `getInitializedConditionals($value)`: the ids of the
    /// `IGNORE_ON_UNINITIALIZED_REFERENCE` references in a value.
    pub fn get_initialized_conditionals(value: &Value) -> Vec<String> {
        conditionals(value, InvalidBehavior::IgnoreUninitialized)
    }

    /// The parameters `PhpDumper` gives the container it dumps as files
    /// (`container.build_hash`, `container.build_id`,
    /// `container.build_time`, `container.runtime_mode`), for this
    /// compiled builder standing in for it. Upstream hashes the dumped
    /// code, which this build does not write: the hash here is that of
    /// the compiled parameters, and the id the crc-sized start of the
    /// xxh128 of the hash and time. The env placeholders, which are
    /// random, count as their `%env(NAME)%`, as the dumped code calls
    /// `getEnv()`, and the build parameters of an earlier build do not
    /// count: a rebuilt container then has the same hash.
    pub fn add_build_parameters(&mut self, build_time: i64) {
        let mut parameters = self.parameter_bag.all().clone();
        for name in BUILD_PARAMETERS {
            parameters.remove(&Key::from(name));
        }
        let parameters = self.env_names_in(&Value::Array(parameters));
        let mut hash = Self::hash(&parameters).replace(['.', '_'], "x");
        if let Some(first) = hash.get(..1) {
            let upper = first.to_ascii_uppercase();
            hash.replace_range(..1, &upper);
        }
        let digest = xxh128(format!("{hash}{build_time}").as_bytes());
        let id = String::from_utf8_lossy(digest.get(..8).unwrap_or(&digest)).into_owned();
        self.parameter_bag.add_build_parameters(&[
            ("container.build_hash", Value::from(hash)),
            ("container.build_id", Value::from(id)),
            ("container.build_time", Value::from(build_time)),
            ("container.runtime_mode", Value::from("web=0")),
        ]);
    }

    /// `hash($value)`: 7 characters of the base64 of the xxh128 of the
    /// serialized value, `/` and `+` as `.` and `_`.
    pub fn hash(value: &Value) -> String {
        let form = serialized_form(value, &mut HashMap::new());
        let hex = xxh128(&serialize_with_references(&form));
        let raw: Vec<u8> = hex
            .chunks(2)
            .filter_map(|pair| {
                std::str::from_utf8(pair)
                    .ok()
                    .and_then(|p| u8::from_str_radix(p, 16).ok())
            })
            .collect();
        php2rs_compatibility_tools::value::base64::encode(&raw)
            .chars()
            .take(7)
            .map(|c| match c {
                '/' => '.',
                '+' => '_',
                c => c,
            })
            .collect()
    }

    /// `Container::getEnv()` through the processor of the prefix in the
    /// `container.env_var_processors_locator` service, when a shared
    /// builder has one (as after `RegisterEnvVarProcessorsPass`), cached;
    /// `None` without such a processor. The processor (a service) and the
    /// `$getEnv` it is given call the builder back, so it runs with the
    /// builder parked. `EnvVarProcessor`'s own prefixes stay with the
    /// builder's `EnvVarResolver`, which ports it.
    fn get_env_from_processors(&mut self, name: &str, env_name: &str) -> Result<Option<Value>> {
        let Some(shared) = self.shared.as_ref().and_then(Shared::container) else {
            return Ok(None);
        };
        if !self.knows(crate::container::ENV_VAR_PROCESSORS_LOCATOR) {
            return Ok(None);
        }
        let (prefix, local_name, has_prefix) = match name.find(':') {
            Some(i) => (&name[..i], &name[i + 1..], true),
            None => ("string", name, false),
        };
        // The core prefixes are `EnvVarProcessor`'s, which the builder's
        // `EnvVarResolver` is (with the kernel's `$_ENV`/`$_SERVER` for a
        // booted kernel): only another processor's prefix goes to its
        // service.
        if crate::env_var_processor::PROVIDED_TYPES
            .iter()
            .any(|(core, _)| *core == prefix)
        {
            return Ok(None);
        }
        let processors = self
            .get(
                crate::container::ENV_VAR_PROCESSORS_LOCATOR,
                InvalidBehavior::Exception,
            )?
            .unwrap_or_default();
        let Some(processor) = self.parked(|| env::locator_processor(&processors, prefix))? else {
            return Ok(None);
        };
        let prefix = if has_prefix { prefix } else { "" };
        self.resolving.push(env_name.to_owned());
        let result = self.parked(|| {
            processor.get_env(prefix, local_name, &|n: &str| {
                lazy::with_locked(&shared, |builder| builder.get_env(n))
            })
        });
        self.unresolve(env_name);
        let value = result?;
        self.env_cache.insert(name, value.clone());
        Ok(Some(value))
    }

    /// `getEnv($name)`: `Container::getEnv()` (cached, circular uses
    /// refused) through the processor of its prefix
    /// ([`Self::get_env_from_processors`]), else the [`EnvVarResolver`],
    /// then the builder's placeholder handling.
    pub fn get_env(&mut self, name: &str) -> Result<Value> {
        let env_name = format!("env({name})");
        if self.resolving.contains(&env_name) {
            return Err(Error::parameter_circular_reference(self.resolving.clone()));
        }
        let value = if let Some(cached) = self.env_cache.get(name) {
            cached.clone()
        } else if let Some(value) = self.get_env_from_processors(name, &env_name)? {
            value
        } else {
            let resolver = self
                .env_var_resolver
                .clone()
                .unwrap_or_else(|| Arc::new(DefaultEnvVarResolver));
            let (prefix, local_name) = match name.find(':') {
                Some(i) => (&name[..i], &name[i + 1..]),
                None => ("", name),
            };
            self.resolving.push(env_name.clone());
            let result = {
                let parameters = self.parameter_bag.clone();
                let result = resolver.get_env(prefix, local_name, &parameters, &mut |n: &str| {
                    self.get_env(n)
                });
                self.parameter_bag.merge_env_placeholders(&parameters);
                result
            };
            self.unresolve(&env_name);
            let value = result?;
            self.env_cache.insert(name, value.clone());
            value
        };

        let Value::String(text) = &value else {
            return Ok(value);
        };
        // A compiled builder that creates services at run time reads the
        // placeholders it kept, as the dumped container's parameters
        // are resolved.
        let env_placeholders = if self.parameter_bag.is_env_placeholder() {
            self.parameter_bag.get_env_placeholders()
        } else if self.run_time_envs {
            self.env_placeholders.clone()
        } else {
            return Ok(value);
        };
        let text = text.to_string_lossy().into_owned();
        if env_placeholders
            .get(name)
            .is_some_and(|ps| ps.contains(&text))
        {
            let bag = ParameterBag::new(self.parameter_bag.all())?;
            return Ok(bag.unescape_value(&bag.get(&env_name)?));
        }
        for (env, placeholders) in env_placeholders.iter() {
            if placeholders.contains(&text) {
                return self.get_env(env);
            }
        }
        self.resolving.push(env_name.clone());
        let escaped = self.parameter_bag.escape_value(&value);
        let result = self.resolve_env_placeholders(escaped, &EnvFormat::Resolve, None);
        self.unresolve(&env_name);
        Ok(self.parameter_bag.unescape_value(&result?))
    }

    fn unresolve(&mut self, env_name: &str) {
        if let Some(at) = self.resolving.iter().rposition(|r| r == env_name) {
            self.resolving.remove(at);
        }
    }
}

/// `Container::getEnv()` without an env var processor for the prefix:
/// `new EnvVarProcessor($this)`, reading the process environment, whose
/// `getParameter()` reads a copy of the builder's parameters (the
/// builder itself is busy resolving).
struct DefaultEnvVarResolver;

impl EnvVarResolver for DefaultEnvVarResolver {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value> {
        use crate::env_var_processor_interface::EnvVarProcessorInterface;

        let container = Arc::new(BuilderParameters(std::sync::Mutex::new(parameters.clone())));
        let processor = crate::env_var_processor::EnvVarProcessor::new(container.clone(), None);
        let get_env = std::cell::RefCell::new(get_env);
        // A name without a prefix is a `string:` one.
        let prefix = if prefix.is_empty() { "string" } else { prefix };
        let result = processor.get_env(prefix, name, &|n| (get_env.borrow_mut())(n));
        container.merge_into(parameters);
        result
    }
}

/// A kernel's `Container::getEnv()` without an env var processor for the
/// prefix: [`DefaultEnvVarResolver`] reading the kernel's `$_ENV`,
/// `$_SERVER` and `getenv()` as they are at each read.
pub struct GlobalsEnvVarResolver(pub Arc<std::sync::Mutex<symfony_dotenv::Globals>>);

impl EnvVarResolver for GlobalsEnvVarResolver {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value> {
        use crate::env_var_processor_interface::EnvVarProcessorInterface;

        let globals = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot();
        let container = Arc::new(BuilderParameters(std::sync::Mutex::new(parameters.clone())));
        let processor = crate::env_var_processor::EnvVarProcessor::new(container.clone(), None)
            .with_globals(Arc::new(std::sync::Mutex::new(globals)));
        let get_env = std::cell::RefCell::new(get_env);
        // A name without a prefix is a `string:` one.
        let prefix = if prefix.is_empty() { "string" } else { prefix };
        let result = processor.get_env(prefix, name, &|n| (get_env.borrow_mut())(n));
        container.merge_into(parameters);
        result
    }

    fn globals(&self) -> Option<crate::class_metadata::SharedGlobals> {
        Some(Arc::clone(&self.0))
    }
}

/// `Container::getEnv()` of a builder whose
/// `container.env_var_processors_locator` service was set to `processors`
/// (`$container->set()`, as `ConfigDebugCommand` does with the running
/// container's locator): the processor of the prefix from that locator,
/// else `fallback` (`new EnvVarProcessor($this)`).
pub struct LocatorEnvVarResolver {
    processors: Value,
    fallback: Arc<dyn EnvVarResolver>,
}

impl LocatorEnvVarResolver {
    pub fn new(processors: Value, fallback: Arc<dyn EnvVarResolver>) -> Self {
        Self {
            processors,
            fallback,
        }
    }
}

impl EnvVarResolver for LocatorEnvVarResolver {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value> {
        use crate::container::EnvProcessorObject;
        use crate::service_locator::ServiceLocator;

        let undefined_method = |value: &Value, method: &str| {
            Error::new(
                ErrorKind::Other("Error".to_owned()),
                format!(
                    "Call to undefined method {}::{method}()",
                    value.debug_type()
                ),
            )
        };
        let Some(processors) = crate::object::downcast::<ServiceLocator>(&self.processors) else {
            return Err(undefined_method(&self.processors, "has"));
        };
        // A name without a prefix is a `string:` one.
        let id = if prefix.is_empty() { "string" } else { prefix };
        if !processors.has(id) {
            return self.fallback.get_env(prefix, name, parameters, get_env);
        }
        let processor = processors.get(id)?;
        let Some(processor) = crate::object::downcast::<EnvProcessorObject>(&processor) else {
            return Err(undefined_method(&processor, "getEnv"));
        };
        let get_env = std::cell::RefCell::new(get_env);
        processor
            .processor()
            .get_env(prefix, name, &|n| (get_env.borrow_mut())(n))
    }

    fn globals(&self) -> Option<crate::class_metadata::SharedGlobals> {
        self.fallback.globals()
    }
}

/// The builder's parameters, as the container of a default
/// `EnvVarProcessor`.
struct BuilderParameters(std::sync::Mutex<ParameterBag>);

impl BuilderParameters {
    /// The env placeholders that `getParameter('env(NAME)')` made here
    /// added to `parameters` (PHP's processor reads the builder itself,
    /// whose bag keeps them).
    fn merge_into(&self, parameters: &ParameterBag) {
        parameters.merge_env_placeholders(
            &self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
    }
}

impl crate::container_interface::ContainerInterface for BuilderParameters {
    fn set(&self, _id: &str, _service: Option<Value>) -> Result<()> {
        Ok(())
    }

    fn get(&self, id: &str, _invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        Err(Error::service_not_found(id, None, Vec::new(), None))
    }

    fn has(&self, _id: &str) -> bool {
        false
    }

    fn initialized(&self, _id: &str) -> bool {
        false
    }

    fn get_parameter(&self, name: &str) -> Result<Value> {
        lock(&self.0).get(name)
    }

    fn has_parameter(&self, name: &str) -> bool {
        lock(&self.0).has(name)
    }

    fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        lock(&self.0).set(name, value)
    }
}

/// `file_exists($path)`, through stream wrappers too.
fn path_exists(path: &str) -> bool {
    symfony_finder::fs::file_exists(path.as_bytes())
}

/// `(int) $value`.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        Value::Bool(b) => i64::from(*b),
        #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) cast")]
        Value::Float(f) => *f as i64,
        Value::String(s) => php2rs_compatibility_tools::value::numeric::string_to_int(s.as_bytes()),
        _ => 0,
    }
}

/// What PHP's `serialize()` writes for the value objects of this package:
/// their `__serialize()` arrays (`Definition`, `Alias`, `Reference` and
/// the `ArgumentTrait` arguments leave their default values out), the
/// properties in declaration order, inherited ones first. Other objects
/// and scalars are as they are. An object met again gives the same form
/// object (`memo`, by the object's address), so that it is written as a
/// back-reference, as PHP writes the same object twice.
#[expect(
    clippy::too_many_lines,
    reason = "one table of upstream's __serialize() methods"
)]
fn serialized_form(value: &Value, memo: &mut HashMap<usize, Value>) -> Value {
    /// `Definition`'s properties, in declaration order.
    const DEFINITION: [&str; 24] = [
        "class",
        "file",
        "factory",
        "shared",
        "deprecation",
        "properties",
        "calls",
        "instanceof",
        "autoconfigured",
        "configurator",
        "tags",
        "public",
        "synthetic",
        "abstract",
        "lazy",
        "decoratedService",
        "autowired",
        "changes",
        "bindings",
        "errors",
        "arguments",
        "innerServiceId",
        "decorationOnInvalid",
        "decorationPriority",
    ];
    const TAGGED_ITERATOR: [&str; 8] = [
        "values",
        "indexAttribute",
        "defaultIndexMethod",
        "defaultPriorityMethod",
        "needsIndexes",
        "exclude",
        "excludeSelf",
        "tag",
    ];
    const BOUND: [&str; 5] = ["value", "identifier", "used", "type", "file"];

    let object = match value {
        Value::Array(array) => {
            let mut form = PhpArray::new();
            for (key, v) in array.iter() {
                form.insert(key.clone(), serialized_form(v, memo));
            }
            return Value::Array(form);
        }
        Value::Object(object) => object,
        v => return v.clone(),
    };
    let address = object_address(object);
    if let Some(form) = memo.get(&address) {
        return form.clone();
    }
    let class = object.class().to_string();
    let mut properties = object.properties();
    if !has_own_form(&class) {
        // Another object (an attribute in a typed reference) keeps its
        // properties; the objects above in them are written by their
        // `__serialize()`.
        if !properties.values().any(has_serialized_form) {
            return value.clone();
        }
        let mut form = PhpArray::new();
        for (key, v) in properties.iter() {
            form.insert(key.clone(), serialized_form(v, memo));
        }
        let form = Value::new_object(
            php2rs_compatibility_tools::value::object::GenericObject::new(class, form),
        );
        memo.insert(address, form.clone());
        return form;
    }
    // `(array) $this`: the properties by name, in the order given.
    let ordered = |properties: &PhpArray, names: &[&str]| -> Vec<(String, Value)> {
        names
            .iter()
            .map(|name| {
                let v = properties
                    .get(&Key::from(*name))
                    .cloned()
                    .unwrap_or(Value::Null);
                ((*name).to_string(), v)
            })
            .collect()
    };
    let pairs: Vec<(String, Value)> =
        if class == Definition::CLASS || class == Definition::CHILD_CLASS {
            if let Some(definition) = Definition::from_value(value) {
                properties.insert(
                    "errors",
                    Value::Array(PhpArray::list(
                        definition.errors().into_iter().map(Value::from),
                    )),
                );
            }
            let mut names = DEFINITION.to_vec();
            if class == Definition::CHILD_CLASS {
                names.push("parent");
            }
            ordered(&properties, &names)
                .into_iter()
                .filter(|(k, v)| v.is_truthy() != (k == "shared"))
                .collect()
        } else if class == Alias::CLASS {
            ordered(&properties, &["public", "deprecation", "id"])
                .into_iter()
                .filter(|(_, v)| v.is_truthy())
                .collect()
        } else if class == Reference::CLASS || class == Reference::TYPED_CLASS {
            let names: &[&str] = if class == Reference::CLASS {
                &["id", "invalidBehavior"]
            } else {
                &["id", "invalidBehavior", "name", "type", "attributes"]
            };
            ordered(&properties, names)
                .into_iter()
                .filter(|(k, v)| {
                    !(k == "invalidBehavior"
                        && matches!(v, Value::Int(i) if *i == InvalidBehavior::Exception.as_int()))
                })
                .collect()
        } else {
            let names: &[&str] =
                if class == ServiceClosureArgument::CLASS || class == IteratorArgument::CLASS {
                    &["values"]
                } else if class == IteratorArgument::TAGGED_CLASS {
                    &TAGGED_ITERATOR
                } else if class == ServiceLocatorArgument::CLASS {
                    &["values", "taggedIteratorArgument"]
                } else if class == AbstractArgument::CLASS {
                    &["text", "context"]
                } else if class == BoundArgument::CLASS {
                    let mut named = PhpArray::new();
                    for (name, v) in BOUND.iter().zip(properties.values()) {
                        named.insert(*name, v.clone());
                    }
                    properties = named;
                    &BOUND
                } else {
                    return value.clone();
                };
            ordered(&properties, names)
                .into_iter()
                .filter(|(_, v)| !v.is_null())
                .collect()
        };
    let mut form = PhpArray::new();
    for (name, v) in pairs {
        form.insert(name.as_str(), serialized_form(&v, memo));
    }
    let form = Value::new_object(
        php2rs_compatibility_tools::value::object::GenericObject::new(class, form),
    );
    memo.insert(address, form.clone());
    form
}

/// Whether `serialized_form()` writes objects of this class by their
/// `__serialize()` method.
fn has_own_form(class: &str) -> bool {
    [
        Definition::CLASS,
        Definition::CHILD_CLASS,
        Alias::CLASS,
        Reference::CLASS,
        Reference::TYPED_CLASS,
        ServiceClosureArgument::CLASS,
        IteratorArgument::CLASS,
        IteratorArgument::TAGGED_CLASS,
        ServiceLocatorArgument::CLASS,
        AbstractArgument::CLASS,
        BoundArgument::CLASS,
    ]
    .contains(&class)
}

/// Whether `serialized_form()` changes the value: it is, or holds, an
/// object of a class with an own form.
fn has_serialized_form(value: &Value) -> bool {
    match value {
        Value::Array(array) => array.values().any(has_serialized_form),
        Value::Object(object) => {
            has_own_form(object.class()) || object.properties().values().any(has_serialized_form)
        }
        _ => false,
    }
}

/// The address of the object a value holds: its identity, as PHP's
/// object handle is.
fn object_address(object: &php2rs_compatibility_tools::value::value::Object) -> usize {
    Arc::as_ptr(object).cast::<()>().addr()
}

/// `serialize($value)`: as `php2rs_compatibility_tools::value::serialize::serialize()`, with an
/// object written a second time as `r:N;`, N the slot PHP gave it when it
/// was first written. PHP numbers every value it writes from 1 (the value
/// itself, then each array element and property in turn; keys are not
/// numbered), back-references included.
fn serialize_with_references(value: &Value) -> Vec<u8> {
    fn string(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(format!("s:{}:\"", bytes.len()).as_bytes());
        out.extend_from_slice(bytes);
        out.extend_from_slice(b"\";");
    }
    fn pairs(
        out: &mut Vec<u8>,
        array: &PhpArray,
        property_names: bool,
        slot: &mut i64,
        seen: &mut HashMap<usize, i64>,
    ) {
        out.extend_from_slice(format!("{}:{{", array.len()).as_bytes());
        for (k, v) in array.iter() {
            match k {
                // Property tables are keyed by strings.
                Key::Int(i) if property_names => string(out, i.to_string().as_bytes()),
                Key::Int(i) => out.extend_from_slice(format!("i:{i};").as_bytes()),
                Key::Str(s) => string(out, s.as_bytes()),
            }
            write(out, v, slot, seen);
        }
        out.push(b'}');
    }
    fn write(out: &mut Vec<u8>, value: &Value, slot: &mut i64, seen: &mut HashMap<usize, i64>) {
        *slot += 1;
        match value {
            Value::Array(array) => {
                out.extend_from_slice(b"a:");
                pairs(out, array, false, slot, seen);
            }
            Value::Object(object)
                if object
                    .downcast_ref::<php2rs_compatibility_tools::value::object::GenericObject>()
                    .is_some() =>
            {
                let address = object_address(object);
                if let Some(first) = seen.get(&address) {
                    out.extend_from_slice(format!("r:{first};").as_bytes());
                    return;
                }
                seen.insert(address, *slot);
                let class = object.class();
                out.extend_from_slice(format!("O:{}:\"{class}\":", class.len()).as_bytes());
                pairs(out, &object.properties(), true, slot, seen);
            }
            v => out.extend_from_slice(
                php2rs_compatibility_tools::value::serialize::serialize(v).as_bytes(),
            ),
        }
    }
    let mut out = Vec::new();
    write(&mut out, value, &mut 0, &mut HashMap::new());
    out
}

fn conditionals(value: &Value, behavior: InvalidBehavior) -> Vec<String> {
    let mut services = Vec::new();
    if let Value::Array(array) = value {
        for v in array.values() {
            for s in conditionals(v, behavior) {
                push_unique(&mut services, &s);
            }
        }
    } else if let Some(reference) = Reference::from_value(value)
        && reference.invalid_behavior() == behavior
    {
        services.push(reference.id().to_string());
    }
    services
}

/// `escapeParameters($parameters)`.
fn escape_parameters(parameters: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in parameters.iter() {
        let escaped = match v {
            Value::Array(a) => Value::Array(escape_parameters(a)),
            Value::String(s) => Value::String(PhpString::from(
                String::from_utf8_lossy(s.as_bytes()).replace('%', "%%"),
            )),
            other => other.clone(),
        };
        out.insert(k.clone(), escaped);
    }
    out
}

/// `sprintf($format, $env)`.
fn sprintf_env(format: &[u8], env: &str) -> Result<Value> {
    symfony_config::php::sprintf(format, &[Value::from(env)])
        .map(|s| Value::String(PhpString::from(s)))
        .map_err(|e| config_error(&e))
}

/// `Target::getParsedName()`: `lcfirst(str_replace(' ', '',
/// ucwords(preg_replace('/[^a-zA-Z0-9\x7f-\xff]++/', ' ', $name))))`.
pub(crate) fn target_parsed_name(name: &str) -> String {
    let mut out = Vec::with_capacity(name.len());
    let mut upper_next = true;
    for &b in name.as_bytes() {
        if b.is_ascii_alphanumeric() || b >= 0x7f {
            out.push(if upper_next {
                b.to_ascii_uppercase()
            } else {
                b
            });
            upper_next = false;
        } else {
            upper_next = true;
        }
    }
    if let Some(first) = out.first_mut() {
        first.make_ascii_lowercase();
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn contains_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// `str_ireplace($search, $replace, $subject)`.
fn replace_ignore_case(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if !search.is_empty()
            && subject.len() - i >= search.len()
            && subject[i..i + search.len()].eq_ignore_ascii_case(search)
        {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// `preg_replace_callback()` of the env placeholders of a text, all at
/// once: the replacements (by lowercase placeholder) are not scanned.
fn replace_placeholders(text: &[u8], replacements: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    for placeholder in find_placeholders(text) {
        // The matches are slices of the text, in order.
        let Some(at) = rest
            .windows(placeholder.len())
            .position(|window| window == placeholder)
        else {
            break;
        };
        out.extend_from_slice(&rest[..at]);
        let name = placeholder.to_ascii_lowercase();
        match replacements.iter().find(|(from, _)| *from == name) {
            Some((_, to)) => out.extend_from_slice(to),
            None => out.extend_from_slice(placeholder),
        }
        rest = &rest[at + placeholder.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// `preg_match_all('/env_[a-f0-9]{16}_\w+_[a-f0-9]{32}/Ui', $value)`:
/// the matches, in order (`U` makes `\w+` lazy).
fn find_placeholders(text: &[u8]) -> Vec<&[u8]> {
    let hex = |b: &u8| b.is_ascii_hexdigit();
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let mut found = Vec::new();
    let mut i = 0;
    'scan: while i + 4 <= text.len() {
        let start = i;
        let rest = &text[i..];
        if rest.len() > 4 + 16
            && rest[..4].eq_ignore_ascii_case(b"env_")
            && rest[4..20].iter().all(hex)
            && rest[20] == b'_'
        {
            // `\w+?` then `_` and 32 hex digits.
            let mut k = 21;
            while k < rest.len() && word(&rest[k]) {
                let end = k + 1;
                if rest.len() >= end + 33
                    && rest[end] == b'_'
                    && rest[end + 1..end + 33].iter().all(hex)
                {
                    found.push(&text[start..start + end + 33]);
                    i = start + end + 33;
                    continue 'scan;
                }
                k += 1;
            }
        }
        i += 1;
    }
    found
}

/// A built container shared as a `ContainerInterface` (what a kernel holds
/// after `compile()`): `ContainerBuilder extends Container`, whose methods
/// a `&self` caller reaches through the lock.
impl crate::container_interface::ContainerInterface for std::sync::Mutex<ContainerBuilder> {
    /// The dumped container's `Container::set()`: a public service that
    /// is not created yet can be replaced (as `KernelTestCase` tests do
    /// with `self::getContainer()->set()`); a private one cannot.
    fn set(&self, id: &str, service: Option<Value>) -> Result<()> {
        with_builder(self, |builder| set_on_compiled(builder, id, service))
    }

    fn get(&self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        with_builder(self, |builder| builder.get(id, invalid_behavior))
    }

    fn has(&self, id: &str) -> bool {
        with_builder(self, |builder| builder.has(id))
    }

    fn initialized(&self, id: &str) -> bool {
        with_builder(self, |builder| builder.initialized(id))
    }

    /// The dumped container resolves `%env()%` parameters when they are
    /// read (`getDynamicParameter()` calls `getEnv()`, through the
    /// `container.env_var_processors_locator` processors), so the env
    /// placeholders `compile(false)` keeps are resolved here.
    fn get_parameter(&self, name: &str) -> Result<Value> {
        let value = with_builder(self, |builder| builder.get_parameter(name))?;
        for env in env::used_envs(self, &value)? {
            env::get_env(self, &env)?;
        }
        with_builder(self, |builder| {
            let escaped = builder.parameter_bag.escape_value(&value);
            let resolved = builder.resolve_env_placeholders(escaped, &EnvFormat::Resolve, None)?;
            Ok(builder.parameter_bag.unescape_value(&resolved))
        })
    }

    /// The values are those of [`Self::get_parameter`].
    fn all_parameters(&self) -> Result<PhpArray> {
        let all = with_builder(self, |builder| builder.parameter_bag.all().clone());
        let value = |name: &Key| self.get_parameter(&String::from_utf8_lossy(&name.bytes()));
        all.iter()
            .map(|(name, _)| Ok((name.clone(), value(name)?)))
            .collect()
    }

    fn has_parameter(&self, name: &str) -> bool {
        with_builder(self, |builder| builder.has_parameter(name))
    }

    fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        with_builder(self, |builder| builder.set_parameter(name, value))
    }

    fn shutdown(&self) -> Result<()> {
        with_builder(self, ContainerBuilder::shutdown)
    }

    fn as_container(&self) -> Option<&dyn crate::container_interface::ContainerProtected> {
        Some(self)
    }
}

/// `ContainerBuilder extends Container`: its `$privates`, `$factories`
/// and `Container` methods, through the lock. A factory is called with
/// the lock held, so it must not call the builder back.
impl crate::container_interface::ContainerProtected for std::sync::Mutex<ContainerBuilder> {
    fn to_value(&self) -> Value {
        with_builder(self, |builder| builder.this().unwrap_or_default())
    }

    fn has_service(&self, id: &str) -> bool {
        with_builder(self, |builder| builder.services.contains_key(id))
    }

    fn has_private(&self, id: &str) -> bool {
        with_builder(self, |builder| builder.privates.contains_key(id))
    }

    fn set_private(&self, id: &str, service: Option<Value>) {
        with_builder(self, |builder| match service {
            Some(service) if !matches!(service, Value::Null) => {
                builder.privates.insert(id, service);
            }
            _ => {
                builder.privates.remove(id);
            }
        });
    }

    fn set_factory(&self, id: &str, factory: Value) {
        with_builder(self, |builder| builder.factories.insert(id, factory));
    }

    fn reset(&self) {
        with_builder(self, ContainerBuilder::reset);
    }

    fn compile(&self) -> Result<()> {
        with_builder(self, |builder| builder.compile(false))
    }

    fn is_compiled(&self) -> bool {
        with_builder(self, |builder| builder.is_compiled())
    }

    fn get_service_ids(&self) -> Vec<String> {
        with_builder(self, |builder| builder.get_service_ids())
    }

    fn get_removed_ids(&self) -> Vec<String> {
        with_builder(self, |builder| {
            builder
                .get_removed_ids()
                .iter()
                .map(|(id, _)| id.to_owned())
                .collect()
        })
    }

    fn find_service_id(&self, service: &Value) -> Option<String> {
        with_builder(self, |builder| {
            builder
                .services
                .id_of(service)
                .or_else(|| builder.privates.id_of(service))
        })
    }
}

/// `Container::set()` on a compiled builder (see the `ContainerInterface`
/// implementation of the shared builder).
fn set_on_compiled(builder: &mut ContainerBuilder, id: &str, service: Option<Value>) -> Result<()> {
    if builder.compiled
        && let Some(definition) = builder.definitions.get(id)
        && !definition.is_synthetic()
    {
        if !definition.is_public() {
            return Err(Error::invalid_argument(if service.is_none() {
                format!("The \"{id}\" service is private, you cannot unset it.")
            } else {
                format!("The \"{id}\" service is private, you cannot replace it.")
            }));
        }
        if builder.services.contains_key(id) {
            return Err(Error::invalid_argument(format!(
                "The \"{id}\" service is already initialized, you cannot replace it."
            )));
        }
        match service {
            None => {
                builder.services.remove(id);
            }
            Some(service) => {
                builder.services.insert(id, service);
            }
        }
        return Ok(());
    }
    if builder.compiled && builder.removed_ids.contains_key(id) {
        return Err(Error::invalid_argument(if service.is_none() {
            format!("The \"{id}\" service is private, you cannot unset it.")
        } else {
            format!("The \"{id}\" service is private, you cannot replace it.")
        }));
    }
    builder.set(id, service)
}

/// The container a `Container` object value is: a dumped `Container`, or
/// the shared `ContainerBuilder` behind its `service_container` value.
pub fn container_of(
    value: &Value,
) -> Option<Arc<dyn crate::container_interface::ContainerProtected>> {
    if let Some(container) = crate::object::downcast::<crate::container::Container>(value) {
        return container
            .arc()
            .map(|c| c as Arc<dyn crate::container_interface::ContainerProtected>);
    }
    lazy::shared_builder(value)
        .map(|b| b as Arc<dyn crate::container_interface::ContainerProtected>)
}

/// What a service holds of the container it was given: the container
/// lives as long as a service holding this does, and is freed with the
/// last of them ([`crate::container_link`]). It is a `ContainerInterface`
/// itself, or gives the container with [`Self::upgrade`].
#[derive(Debug, Clone)]
pub enum ServiceContainer {
    /// A dumped container.
    Compiled(ContainerHandle<crate::container::Container>),
    /// A builder that a kernel shares.
    Builder(ContainerHandle<std::sync::Mutex<ContainerBuilder>>),
}

impl ServiceContainer {
    /// The handle of the container a value is ([`container_of`]).
    pub fn from_value(value: &Value) -> Option<Self> {
        if let Some(container) = crate::object::downcast::<crate::container::Container>(value) {
            return Some(Self::Compiled(container.downgrade()));
        }
        lazy::handle_of(value).map(Self::Builder)
    }

    /// The container; `None` while it is being freed.
    pub fn upgrade(&self) -> Option<Arc<dyn crate::container_interface::ContainerProtected>> {
        match self {
            Self::Compiled(container) => container
                .upgrade()
                .map(|c| c as Arc<dyn crate::container_interface::ContainerProtected>),
            Self::Builder(container) => container
                .upgrade()
                .map(|c| c as Arc<dyn crate::container_interface::ContainerProtected>),
        }
    }

    fn container(&self) -> Result<Arc<dyn crate::container_interface::ContainerProtected>> {
        self.upgrade()
            .ok_or_else(|| Error::logic("The container this service was created by is gone."))
    }
}

/// [`container_of`] for a service that keeps its container: a
/// [`ServiceContainer`].
pub fn container_handle_of(
    value: &Value,
) -> Option<Arc<dyn crate::container_interface::ContainerInterface>> {
    ServiceContainer::from_value(value)
        .map(|c| Arc::new(c) as Arc<dyn crate::container_interface::ContainerInterface>)
}

impl crate::container_interface::ContainerInterface for ServiceContainer {
    fn set(&self, id: &str, service: Option<Value>) -> Result<()> {
        self.container()?.set(id, service)
    }

    fn get(&self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        self.container()?.get(id, invalid_behavior)
    }

    fn has(&self, id: &str) -> bool {
        self.upgrade().is_some_and(|container| container.has(id))
    }

    fn initialized(&self, id: &str) -> bool {
        self.upgrade()
            .is_some_and(|container| container.initialized(id))
    }

    fn get_parameter(&self, name: &str) -> Result<Value> {
        self.container()?.get_parameter(name)
    }

    fn all_parameters(&self) -> Result<PhpArray> {
        self.container()?.all_parameters()
    }

    fn has_parameter(&self, name: &str) -> bool {
        self.upgrade()
            .is_some_and(|container| container.has_parameter(name))
    }

    fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        self.container()?.set_parameter(name, value)
    }
}

/// `f` on the shared builder: the one parked on this thread while it runs
/// user code (a factory, or an env var processor, which may call the
/// container back), else the builder locked.
pub(super) fn with_builder<R>(
    builder: &std::sync::Mutex<ContainerBuilder>,
    f: impl FnOnce(&mut ContainerBuilder) -> R,
) -> R {
    match park::with_parked(builder, f) {
        Ok(result) => result,
        Err(f) => f(&mut lock(builder)),
    }
}

fn lock<T>(builder: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    builder
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `ContainerBuilder::willBeAvailable($package, $class, $parentPackages)`:
/// whether the class will be available in the application. The class
/// must exist in `classes` (the autoloader); Composer's data is what the
/// application registered with [`symfony_config::composer`]. A converted
/// application that registers no package, or no dev requirement, has
/// every package installed for production, so this is `class_exists() ||
/// interface_exists() || trait_exists()` there. A package only the root's
/// require-dev reaches (an upstream package's test install) is available
/// only when a parent package is the root or dev-only too.
pub fn will_be_available(
    classes: &ClassRegistry,
    package: &str,
    class: &str,
    parent_packages: &[&str],
) -> bool {
    if classes.class(class).is_none() {
        return false;
    }

    if !composer::is_installed(package, true) || composer::is_installed(package, false) {
        return true;
    }

    // the package is installed but in dev-mode only, check if this applies to one of the parent packages too

    let root_package = composer::root_package_name().unwrap_or_default();

    if root_package == "symfony/symfony" {
        return true;
    }

    parent_packages.iter().any(|parent_package| {
        root_package == *parent_package
            || (composer::is_installed(parent_package, true)
                && !composer::is_installed(parent_package, false))
    })
}
