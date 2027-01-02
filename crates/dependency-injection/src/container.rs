//! Port of Symfony\Component\DependencyInjection\Container.php: the
//! run-time container.
//!
//! A PHP compiled container is a subclass that fills `$methodMap` and
//! `$fileMap` and defines a protected factory method per service. Here the
//! subclass is data: a [`ContainerClass`] gives the class name, the
//! `$methodMap` (id => method name) with a method table (method name =>
//! [`ServiceFactory`]), the `$fileMap` (id => file name) with a file table
//! (file name => factory, what `require $file` runs), the aliases, the
//! synthetic ids, the removed ids (`getRemovedIds()`) and the
//! `privates['service_container']` initializer. Generated code builds one
//! and calls [`Container::from_class`]. A factory gets the container, as
//! a method gets `$this`, and stores a shared service with
//! [`Container::store_service`] or [`Container::store_private`], as
//! `$this->services[$id] = ...` does.
//!
//! A container is always in an `Arc` (it is the `service_container`
//! service, an object value `get()` returns) and keeps its state behind a
//! mutex, which no method holds while it calls a factory, a service or a
//! processor. Services are php-value object values; a `null` service is
//! `None`.
//!
//! `getEnv()` looks its processors up in the
//! `container.env_var_processors_locator` service, a [`ServiceLocator`]
//! whose entries are [`EnvProcessorObject`]s (an [`EnvProcessor`] as a
//! service). The fallback `new EnvVarProcessor($this)` is the factory set
//! with [`Container::set_default_env_var_processor`]; without one, it is
//! an [`crate::env_var_processor::EnvVarProcessor`] on this container.
//!
//! Differences that cannot be kept: `$loading` and `$resolving` are kept
//! per thread, so two threads creating the same service are not a
//! circular reference; `getService()` does not store a `null` result in
//! the registry; the default parameter bag is a `ParameterBag`, not an
//! `EnvPlaceholderParameterBag`; containers are not cloneable, as
//! upstream's private `__clone()`.
//!
//! Not ported yet: a compiled container's `getParameterBag()` holds only
//! its static parameters; its dynamic ones (`getDynamicParameter()`) are
//! read with `getParameter()`.
//!
//! Upstream: symfony/dependency-injection Container.php

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::mem::take;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::container_interface::{ContainerInterface, ContainerProtected, InvalidBehavior};
use crate::container_link::{ContainerHandle, Services, Shared, creating};
use crate::exception::{Error, ErrorKind, Result};
use crate::object::downcast;
use crate::ordered_map::{OrderedMap, ThreadStack};
use crate::parameter_bag::ParameterBag;
use crate::service_locator::ServiceLocator;
use crate::service_object::{reset_services, undefined_method};
use crate::services_resetter::{ResetMap, ResetMethod};

/// `Symfony\Component\DependencyInjection\Container`.
pub const CONTAINER_CLASS: &str = "Symfony\\Component\\DependencyInjection\\Container";

/// The id of the container itself.
pub const SERVICE_CONTAINER: &str = "service_container";

/// The id of the env var processors locator.
pub const ENV_VAR_PROCESSORS_LOCATOR: &str = "container.env_var_processors_locator";

/// A factory method or file: creates a service of the container it gets.
pub type ServiceFactory = Arc<dyn Fn(&Container) -> Result<Value> + Send + Sync>;

/// The `privates['service_container']` initializer of a dumped container.
pub type Initializer = Box<dyn FnOnce(&Container) -> Result<()> + Send>;

/// The fallback `new EnvVarProcessor($this)`.
pub type DefaultEnvProcessor = Arc<dyn Fn(&Container) -> Arc<dyn EnvProcessor> + Send + Sync>;

/// An env var processor as `getEnv()` calls it:
/// `$processor->getEnv($prefix, $name, $getEnv)`.
/// The processor interface the container calls (`EnvVarProcessorInterface`).
pub use crate::env_var_processor_interface::EnvVarProcessorInterface as EnvProcessor;

/// An [`EnvProcessor`] as a service object.
pub struct EnvProcessorObject {
    class: String,
    processor: Arc<dyn EnvProcessor>,
    interfaces: Vec<String>,
    reset: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl EnvProcessorObject {
    pub fn new(class: impl Into<String>, processor: Arc<dyn EnvProcessor>) -> Self {
        Self {
            class: class.into(),
            processor,
            interfaces: Vec::new(),
            reset: None,
        }
    }

    /// The same object, an instance of `interfaces` too.
    #[must_use]
    pub fn with_interfaces(mut self, interfaces: &[&str]) -> Self {
        self.interfaces = interfaces.iter().map(|i| (*i).to_owned()).collect();
        self
    }

    /// The same object, whose `reset()` method runs `reset`.
    #[must_use]
    pub fn with_reset(mut self, reset: impl Fn() + Send + Sync + 'static) -> Self {
        self.reset = Some(Arc::new(reset));
        self
    }

    /// The processor as an object value.
    pub fn value(class: impl Into<String>, processor: Arc<dyn EnvProcessor>) -> Value {
        Value::Object(Arc::new(Self::new(class, processor)))
    }

    pub fn processor(&self) -> &Arc<dyn EnvProcessor> {
        &self.processor
    }

    /// `$this === $processor`: whether the object is of this processor.
    pub(crate) fn is_of(&self, processor: &crate::env_var_processor::EnvVarProcessor) -> bool {
        Arc::as_ptr(&self.processor).cast::<()>() == std::ptr::from_ref(processor).cast::<()>()
    }
}

impl fmt::Debug for EnvProcessorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{:p}", self.class, std::ptr::from_ref(self))
    }
}

impl php2rs_compatibility_tools::value::value::PhpObject for EnvProcessorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || self
                .interfaces
                .iter()
                .any(|i| i.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.reset.iter().map(|_| "reset".to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let reset = self
            .reset
            .as_ref()
            .filter(|_| name.eq_ignore_ascii_case("reset"))?;
        reset();
        Some(Ok(Value::Null))
    }
}

/// What a compiled container subclass declares.
#[derive(Default)]
pub struct ContainerClass {
    /// The class name; `Container` when `None`.
    pub class: Option<String>,
    /// `$methodMap`: id => method name.
    pub method_map: Vec<(String, String)>,
    /// The factory methods, by name.
    pub methods: Vec<(String, ServiceFactory)>,
    /// `$fileMap`: id => file name.
    pub file_map: Vec<(String, String)>,
    /// What `load($file)` runs, by file name.
    pub files: Vec<(String, ServiceFactory)>,
    /// `$aliases`: alias => id.
    pub aliases: Vec<(String, String)>,
    /// `$syntheticIds`.
    pub synthetic_ids: Vec<String>,
    /// `getRemovedIds()`.
    pub removed_ids: Vec<String>,
    /// `$privates['service_container']`: run by the first `set()`.
    pub initializer: Option<Initializer>,
    /// `getDynamicParameter()`: the parameters computed on first use
    /// (those holding `%env()%`), by name.
    pub dynamic_parameters: Vec<(String, ServiceFactory)>,
}

/// The registry argument of `getService()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registry {
    /// `'services'`.
    Services,
    /// `'privates'`.
    Privates,
}

/// The `$load` argument of `getService()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    /// `false`: call the factory method.
    Method,
    /// `true`: load the factory file.
    File,
    /// A string: the message of the `RuntimeException` to throw.
    Error(String),
}

struct State {
    parameter_bag: ParameterBag,
    services: Services,
    privates: Services,
    factories: OrderedMap<ServiceFactory>,
    private_factories: OrderedMap<ServiceFactory>,
    aliases: OrderedMap<String>,
    env_cache: HashMap<String, Value>,
    compiled: bool,
    reset_map: Option<ResetMap>,
    initializer: Option<Initializer>,
    /// `$dynamicParameters`, once loaded.
    dynamic_values: HashMap<String, Value>,
}

/// `Container`.
pub struct Container {
    this: Shared<Self>,
    class: String,
    method_map: OrderedMap<String>,
    methods: HashMap<String, ServiceFactory>,
    file_map: OrderedMap<String>,
    files: HashMap<String, ServiceFactory>,
    synthetic_ids: HashSet<String>,
    removed_ids: OrderedMap<()>,
    dynamic_parameters: OrderedMap<ServiceFactory>,
    state: Mutex<State>,
    loading: ThreadStack,
    resolving: ThreadStack,
    default_env_processor: Mutex<Option<DefaultEnvProcessor>>,
}

impl fmt::Debug for Container {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{:p}", self.class, std::ptr::from_ref(self))
    }
}

impl php2rs_compatibility_tools::value::value::PhpObject for Container {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// The public methods an expression calls on `container`.
    fn methods(&self) -> Vec<String> {
        ["get", "has", "initialized", "getParameter", "hasParameter"]
            .map(String::from)
            .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let text = |i: usize| {
            arguments
                .get(i)
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        };
        let result = match name.to_ascii_lowercase().as_str() {
            "get" => {
                let behavior = match arguments.get(1) {
                    Some(Value::Int(i)) => InvalidBehavior::from_int(*i).unwrap_or_default(),
                    _ => InvalidBehavior::default(),
                };
                self.get(&text(0), behavior)
                    .map(|service| service.unwrap_or(Value::Null))
            }
            "has" => Ok(Value::Bool(self.has(&text(0)))),
            "initialized" => Ok(Value::Bool(self.initialized(&text(0)))),
            "getparameter" => self.get_parameter(&text(0)),
            "hasparameter" => Ok(Value::Bool(self.has_parameter(&text(0)))),
            _ => return None,
        };
        Some(result.map_err(crate::exception::to_thrown))
    }
}

fn not_a_service(value: Value) -> Option<Value> {
    match value {
        Value::Null => None,
        v => Some(v),
    }
}

/// A container whose last owner let it go lives on in the services that
/// still hold a handle of it ([`crate::container_link`]).
impl Drop for Container {
    fn drop(&mut self) {
        let Some(survival) = self.this.let_go() else {
            return;
        };
        let released = {
            let mut state = self.state();
            (state.services.release(), state.privates.release())
        };
        // dropped unlocked
        drop(released);
        if !survival.is_held() {
            return;
        }
        let state = State {
            parameter_bag: ParameterBag::default(),
            services: Services::default(),
            privates: Services::default(),
            factories: OrderedMap::new(),
            private_factories: OrderedMap::new(),
            aliases: OrderedMap::new(),
            env_cache: HashMap::new(),
            compiled: false,
            reset_map: None,
            initializer: None,
            dynamic_values: HashMap::new(),
        };
        let state = std::mem::replace(&mut *self.state(), state);
        let container = Arc::new_cyclic(|this| Self {
            this: survival.shared(this.clone()),
            class: take(&mut self.class),
            method_map: take(&mut self.method_map),
            methods: take(&mut self.methods),
            file_map: take(&mut self.file_map),
            files: take(&mut self.files),
            synthetic_ids: take(&mut self.synthetic_ids),
            removed_ids: take(&mut self.removed_ids),
            dynamic_parameters: take(&mut self.dynamic_parameters),
            state: Mutex::new(state),
            loading: take(&mut self.loading),
            resolving: take(&mut self.resolving),
            default_env_processor: take(&mut self.default_env_processor),
        });
        survival.keep(container);
    }
}

/// PHP's falsy strings: `''` and `'0'`.
pub(crate) fn is_falsy_id(id: &str) -> bool {
    id.is_empty() || id == "0"
}

impl Container {
    /// `new Container($parameterBag)`.
    pub fn new(parameter_bag: Option<ParameterBag>) -> Arc<Self> {
        Self::from_class(parameter_bag, ContainerClass::default())
    }

    /// A compiled container subclass: `new $class($parameterBag)`.
    pub fn from_class(parameter_bag: Option<ParameterBag>, class: ContainerClass) -> Arc<Self> {
        let parameter_bag = parameter_bag.unwrap_or_default();
        Arc::new_cyclic(|this| Self {
            this: Shared::new(this.clone()),
            class: class.class.unwrap_or_else(|| CONTAINER_CLASS.to_owned()),
            method_map: class.method_map.into_iter().collect(),
            methods: class.methods.into_iter().collect(),
            file_map: class.file_map.into_iter().collect(),
            files: class.files.into_iter().collect(),
            synthetic_ids: class.synthetic_ids.into_iter().collect(),
            removed_ids: class.removed_ids.into_iter().map(|id| (id, ())).collect(),
            dynamic_parameters: class.dynamic_parameters.into_iter().collect(),
            state: Mutex::new(State {
                parameter_bag,
                services: Services::default(),
                privates: Services::default(),
                factories: OrderedMap::new(),
                private_factories: OrderedMap::new(),
                aliases: class.aliases.into_iter().collect(),
                env_cache: HashMap::new(),
                compiled: false,
                reset_map: None,
                initializer: class.initializer,
                dynamic_values: HashMap::new(),
            }),
            loading: ThreadStack::default(),
            resolving: ThreadStack::default(),
            default_env_processor: Mutex::new(None),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The class name.
    pub fn class(&self) -> &str {
        &self.class
    }

    /// The container as an object value (`$this`).
    pub fn to_value(&self) -> Value {
        self.this
            .container()
            .map_or(Value::Null, |this| Value::Object(this))
    }

    /// The container as a shared handle, while it is alive.
    pub(crate) fn arc(&self) -> Option<Arc<Self>> {
        self.this.container()
    }

    /// Whether `value` is this container (`$value === $this`).
    pub fn is_self(&self, value: &Value) -> bool {
        downcast::<Self>(value).is_some_and(|c| std::ptr::eq(c, self))
    }

    /// `compile()`: resolves the parameters and freezes the bag.
    pub fn compile(&self) -> Result<()> {
        let mut state = self.state();
        state.parameter_bag.resolve()?;
        let bag = &state.parameter_bag;
        let frozen = ParameterBag::frozen(
            bag.all().clone(),
            bag.all_deprecated().to_vec(),
            bag.all_non_empty().to_vec(),
        );
        state.parameter_bag = frozen;
        state.compiled = true;
        Ok(())
    }

    /// `isCompiled()`.
    pub fn is_compiled(&self) -> bool {
        self.state().compiled
    }

    /// `getParameterBag()`, as a copy.
    pub fn get_parameter_bag(&self) -> ParameterBag {
        self.state().parameter_bag.clone()
    }

    /// Reads the parameter bag.
    pub fn with_parameter_bag<R>(&self, f: impl FnOnce(&ParameterBag) -> R) -> R {
        f(&self.state().parameter_bag)
    }

    /// Changes the parameter bag (`getParameterBag()->...`).
    pub fn with_parameter_bag_mut<R>(&self, f: impl FnOnce(&mut ParameterBag) -> R) -> R {
        f(&mut self.state().parameter_bag)
    }

    /// `getParameter($name)`: a dynamic parameter of a compiled container
    /// is computed on first use (`getDynamicParameter()`), then kept.
    pub fn get_parameter(&self, name: &str) -> Result<Value> {
        if let Some(factory) = self.dynamic_parameters.get(name) {
            if let Some(value) = self.state().dynamic_values.get(name) {
                return Ok(value.clone());
            }
            let value = factory(self)?;
            self.state()
                .dynamic_values
                .insert(name.to_owned(), value.clone());
            return Ok(value);
        }
        self.state().parameter_bag.get(name)
    }

    /// `hasParameter($name)`.
    pub fn has_parameter(&self, name: &str) -> bool {
        self.dynamic_parameters.contains_key(name) || self.state().parameter_bag.has(name)
    }

    /// What the closures and generators that a compiled container gives its
    /// services hold of it (`use ($container)`): the container lives as
    /// long as one of them does, and is freed with them
    /// ([`crate::container_link`]).
    pub fn downgrade(&self) -> ContainerHandle<Self> {
        self.this.handle()
    }

    /// `setParameter($name, $value)`.
    pub fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        self.state().parameter_bag.set(name, value)
    }

    /// `set($id, $service)`. Setting a synthetic service to `None` resets
    /// it.
    pub fn set(&self, id: &str, service: Option<Value>) -> Result<()> {
        // Runs the internal initializer; used by the dumped container to
        // include always-needed files.
        let initializer = self.state().initializer.take();
        if let Some(initialize) = initializer {
            initialize(self)?;
        }

        if id == SERVICE_CONTAINER {
            return Err(Error::invalid_argument(
                "You cannot set service \"service_container\".",
            ));
        }

        let mut state = self.state();
        if !(self.file_map.contains_key(id) || self.method_map.contains_key(id)) {
            if self.synthetic_ids.contains(id) || !self.removed_ids.contains_key(id) {
                // no-op
            } else if service.is_none() {
                return Err(Error::invalid_argument(format!(
                    "The \"{id}\" service is private, you cannot unset it."
                )));
            } else {
                return Err(Error::invalid_argument(format!(
                    "The \"{id}\" service is private, you cannot replace it."
                )));
            }
        } else if state.services.contains_key(id) {
            return Err(Error::invalid_argument(format!(
                "The \"{id}\" service is already initialized, you cannot replace it."
            )));
        }

        state.aliases.remove(id);

        match service {
            None => {
                state.services.remove(id);
            }
            Some(service) => state.services.insert(id, service),
        }
        Ok(())
    }

    /// `has($id)`.
    pub fn has(&self, id: &str) -> bool {
        let state = self.state();
        let id = state.aliases.get(id).map_or(id, String::as_str);
        if state.services.contains_key(id) {
            return true;
        }
        if id == SERVICE_CONTAINER {
            return true;
        }
        self.file_map.contains_key(id) || self.method_map.contains_key(id)
    }

    /// `get($id, $invalidBehavior)`.
    pub fn get(&self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        let (id, factory) = {
            let state = self.state();
            if let Some(service) = state.services.get(id) {
                return Ok(Some(service));
            }
            let id = state
                .aliases
                .get(id)
                .cloned()
                .unwrap_or_else(|| id.to_owned());
            if let Some(service) = state.services.get(&id) {
                return Ok(Some(service));
            }
            if id == SERVICE_CONTAINER {
                return Ok(not_a_service(self.to_value()));
            }
            let factory = state.factories.get(&id).cloned();
            (id, factory)
        };
        match factory {
            Some(factory) => factory(self).map(not_a_service),
            None => self.make(&id, invalid_behavior),
        }
    }

    /// `get($id)` with the default behaviour, for a service that must
    /// exist.
    pub fn get_service_value(&self, id: &str) -> Result<Value> {
        Ok(self
            .get(id, InvalidBehavior::Exception)?
            .unwrap_or(Value::Null))
    }

    /// `make()`: creates a service.
    fn make(&self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        if self.loading.contains(id) {
            let mut path = self.loading.current();
            path.push(id.to_owned());
            return Err(Error::service_circular_reference(id, path));
        }

        self.loading.push(id);

        let result = match (self.file_map.get(id), self.method_map.get(id)) {
            _ if !(self.file_map.contains_key(id) || self.method_map.contains_key(id)) => None,
            _ if invalid_behavior == InvalidBehavior::IgnoreUninitialized => Some(Ok(None)),
            (Some(file), _) => Some(self.create(|| self.load(file)).map(not_a_service)),
            (None, Some(method)) => Some(
                self.create(|| self.call_factory_method(method))
                    .map(not_a_service),
            ),
            (None, None) => None,
        };

        self.loading.remove(id);

        match result {
            Some(Ok(service)) => return Ok(service),
            Some(Err(e)) => {
                let mut state = self.state();
                state.services.remove(id);
                state.privates.remove(id);
                return Err(e);
            }
            None => {}
        }

        if invalid_behavior == InvalidBehavior::Exception {
            if is_falsy_id(id) {
                return Err(Error::service_not_found(id, None, Vec::new(), None));
            }
            if self.synthetic_ids.contains(id) {
                return Err(Error::service_not_found(
                    id,
                    None,
                    Vec::new(),
                    Some(format!(
                        "The \"{id}\" service is synthetic, it needs to be set at boot time before it can be used."
                    )),
                ));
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
            for known_id in self.get_service_ids() {
                if known_id.is_empty() || known_id.starts_with('.') {
                    continue;
                }
                let lev = php2rs_compatibility_tools::value::string::levenshtein(
                    id.as_bytes(),
                    known_id.as_bytes(),
                );
                #[expect(clippy::cast_precision_loss, reason = "PHP's float division")]
                let close = lev as f64 <= id.len() as f64 / 3.0;
                if close || known_id.contains(id) {
                    alternatives.push(known_id);
                }
            }

            return Err(Error::service_not_found(id, None, alternatives, None));
        }

        Ok(None)
    }

    /// Runs the factory of a service, and notes what the services it
    /// stored hold.
    fn create(&self, factory: impl FnOnce() -> Result<Value>) -> Result<Value> {
        let (service, creation) = creating(factory);
        let released = {
            let mut state = self.state();
            let services = state.services.settle(&creation);
            (services, state.privates.settle(&creation))
        };
        // dropped unlocked
        drop(released);
        service
    }

    fn call_factory_method(&self, method: &str) -> Result<Value> {
        match self.methods.get(method) {
            Some(factory) => factory(self),
            None => Err(undefined_method(&self.class, method)),
        }
    }

    /// `initialized($id)`.
    pub fn initialized(&self, id: &str) -> bool {
        let state = self.state();
        let id = state.aliases.get(id).map_or(id, String::as_str);
        if id == SERVICE_CONTAINER {
            return false;
        }
        state.services.contains_key(id)
    }

    /// `reset()`: resets the services, ignoring their errors, then
    /// forgets every service. The `services_resetter` does it when there
    /// is one; if not, the `ResetInterface` services that are not
    /// uninitialized lazy objects are reset.
    pub fn reset(&self) {
        // A failing reset does not stop the others.
        let _ = self.do_reset(false);
    }

    /// `reset(true)`: the container is being shut down. Returns the first
    /// error, after everything was reset.
    pub fn shutdown(&self) -> Result<()> {
        self.do_reset(true).map_or(Ok(()), Err)
    }

    fn do_reset(&self, shutdown: bool) -> Option<Error> {
        let is_this = |service: &Value| {
            crate::object::downcast::<Self>(service)
                .is_some_and(|container| std::ptr::eq(container, self))
        };
        let throwable = match self.get("services_resetter", InvalidBehavior::Null) {
            Ok(Some(resetter)) if !resetter.is_null() => {
                reset_services(&[resetter], true, shutdown, &is_this)
            }
            Ok(_) => {
                let services = {
                    let state = self.state();
                    state.services.union(&state.privates)
                };
                reset_services(&services, false, shutdown, &is_this)
            }
            Err(e) => Some(e),
        };

        let mut state = self.state();
        state.env_cache.clear();
        let shared = state.services.clear();
        state.factories.clear();
        state.private_factories.clear();
        let private = state.privates.clear();
        state.reset_map = None;
        drop(state);
        // dropped unlocked: their destructors may call the container
        drop((shared, private));
        throwable
    }

    /// `resetEnvCache()`.
    pub fn reset_env_cache(&self) {
        self.state().env_cache.clear();
    }

    /// `getServiceIds()`.
    pub fn get_service_ids(&self) -> Vec<String> {
        let state = self.state();
        let mut seen = HashSet::new();
        std::iter::once(SERVICE_CONTAINER)
            .chain(self.file_map.keys())
            .chain(self.method_map.keys())
            .chain(state.aliases.keys())
            .chain(state.services.keys())
            .filter(|id| seen.insert(*id))
            .map(str::to_owned)
            .collect()
    }

    /// `getRemovedIds()`: the ids, in order.
    pub fn get_removed_ids(&self) -> Vec<String> {
        self.removed_ids.keys().map(str::to_owned).collect()
    }

    /// `isset($this->getRemovedIds()[$id])`.
    pub fn is_removed_id(&self, id: &str) -> bool {
        self.removed_ids.contains_key(id)
    }

    /// `camelize($id)`.
    pub fn camelize(id: &str) -> String {
        let mut spaced = Vec::with_capacity(id.len() * 2);
        for &b in id.as_bytes() {
            match b {
                b'_' => spaced.push(b' '),
                b'.' | b'\\' => spaced.extend_from_slice(b"_ "),
                _ => spaced.push(b),
            }
        }
        // ucwords() with its default delimiters.
        let mut out = Vec::with_capacity(spaced.len());
        let mut word_start = true;
        for b in spaced {
            let delimiter = matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x0b);
            out.push(if word_start {
                b.to_ascii_uppercase()
            } else {
                b
            });
            word_start = delimiter;
        }
        out.retain(|&b| b != b' ');
        String::from_utf8_lossy(&out).into_owned()
    }

    /// `underscore($id)`.
    pub fn underscore(id: &str) -> String {
        let s: Vec<u8> = id
            .bytes()
            .map(|b| if b == b'_' { b'.' } else { b })
            .collect();

        // '/([A-Z]+)([A-Z][a-z])/' => '\1_\2'
        let mut first = Vec::with_capacity(s.len() + 4);
        let mut p = 0;
        while p < s.len() {
            let mut e = p;
            while e < s.len() && s[e].is_ascii_uppercase() {
                e += 1;
            }
            if e - p >= 2 && e < s.len() && s[e].is_ascii_lowercase() {
                first.extend_from_slice(&s[p..e - 1]);
                first.push(b'_');
                first.extend_from_slice(&s[e - 1..=e]);
                p = e + 1;
            } else {
                first.push(s[p]);
                p += 1;
            }
        }

        // '/([a-z\d])([A-Z])/' => '\1_\2'
        let mut second = Vec::with_capacity(first.len() + 4);
        let mut p = 0;
        while p < first.len() {
            let b = first[p];
            second.push(b);
            if (b.is_ascii_lowercase() || b.is_ascii_digit())
                && first.get(p + 1).is_some_and(u8::is_ascii_uppercase)
            {
                second.push(b'_');
                second.push(first[p + 1]);
                p += 2;
            } else {
                p += 1;
            }
        }

        second.make_ascii_lowercase();
        String::from_utf8_lossy(&second).into_owned()
    }

    /// The code `PhpDumper` compiles an expression to, run at run time:
    /// `container` is the container, and `args` (a factory expression's
    /// `new ServiceLocator($arguments)`) gives the arguments by index.
    pub fn evaluate_expression(&self, expression: &str, args: Option<Vec<Value>>) -> Result<Value> {
        let this = self.this.weak();
        let get_env: crate::expression_language_provider::GetEnv =
            Arc::new(move |_: &PhpArray, name: &Value| {
                let name = name
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                match this.upgrade() {
                    Some(container) => container.get_env(&name),
                    None => Ok(Value::Null),
                }
            });
        let language = crate::expression_language::new(None, &[], None, Some(get_env))?;
        let mut values = PhpArray::new();
        values.insert("container", self.to_value());
        if let Some(args) = args {
            let entries = args
                .into_iter()
                .enumerate()
                .map(|(i, value)| {
                    (
                        i.to_string(),
                        crate::service_locator::LocatorEntry::new(move |_| Ok(value.clone())),
                    )
                })
                .collect();
            values.insert("args", ServiceLocator::new(entries).into_value());
        }
        language
            .evaluate(
                php2rs_compatibility_tools::value::PhpString::from(expression),
                &values,
            )
            .map_err(|e| crate::expression_language_provider::from_expression_error(&e))
    }

    /// `load($file)`: runs the factory of a file.
    pub fn load(&self, file: &str) -> Result<Value> {
        match self.files.get(file) {
            Some(factory) => factory(self),
            None => Err(Error::new(
                ErrorKind::Other("Error".to_owned()),
                format!("Failed opening required '{file}'"),
            )),
        }
    }

    /// The closure `Symfony\Bridge\Doctrine\ManagerRegistry::resetService()`
    /// binds into the container: `$factory(true)` called with
    /// `[$this->services, $this->privates]` kept and restored after. It
    /// creates the service `name` (or an alias's target) again: a lazy
    /// service is a new uninitialized lazy object. A compiled method
    /// gives a shared service it already has, so its entry is removed
    /// while the factory runs (PHP's methods create the service anyway).
    pub fn create_service_again(&self, name: &str) -> Result<Value> {
        let (id, services, privates) = {
            let mut state = self.state();
            let id = state
                .aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_owned());
            let kept = (state.services.clone(), state.privates.clone());
            state.services.remove(&id);
            state.privates.remove(&id);
            (id, kept.0, kept.1)
        };
        let result = match (self.file_map.get(&id), self.method_map.get(&id)) {
            (Some(file), _) => self.load(file),
            (None, Some(method)) => self.call_factory_method(method),
            (None, None) => Err(Error::logic(format!(
                "The \"{id}\" service is synthetic and cannot be reset."
            ))),
        };
        let mut state = self.state();
        state.services = services;
        state.privates = privates;
        result
    }

    /// Sets the fallback processor `getEnv()` uses when the locator has
    /// none for a prefix (`new EnvVarProcessor($this)`).
    pub fn set_default_env_var_processor(&self, processor: DefaultEnvProcessor) {
        *self
            .default_env_processor
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(processor);
    }

    /// `getEnv($name)`: an environment variable through the env var
    /// processors.
    pub fn get_env(&self, name: &str) -> Result<Value> {
        let env_name = format!("env({name})");
        if self.resolving.contains(&env_name) {
            return Err(Error::parameter_circular_reference(
                self.resolving.current(),
            ));
        }
        if let Some(value) = self.state().env_cache.get(name) {
            return Ok(value.clone());
        }
        if !self.has(ENV_VAR_PROCESSORS_LOCATOR) {
            self.set(
                ENV_VAR_PROCESSORS_LOCATOR,
                Some(ServiceLocator::new(Vec::new()).into_value()),
            )?;
        }
        let processors = self.get_service_value(ENV_VAR_PROCESSORS_LOCATOR)?;
        let Some(processors) = downcast::<ServiceLocator>(&processors) else {
            return Err(undefined_method(&processors.debug_type(), "has"));
        };

        let (mut prefix, local_name, has_prefix) = match name.find(':') {
            Some(i) => (&name[..i], &name[i + 1..], true),
            None => ("string", name, false),
        };

        let processor: Arc<dyn EnvProcessor> = if processors.has(prefix) {
            let processor = processors.get(prefix)?;
            match downcast::<EnvProcessorObject>(&processor) {
                Some(p) => p.processor.clone(),
                None => return Err(undefined_method(&processor.debug_type(), "getEnv")),
            }
        } else {
            let default = self
                .default_env_processor
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            match default {
                Some(make) => make(self),
                // `new EnvVarProcessor($this)`.
                None => match self.this.container() {
                    Some(this) => {
                        Arc::new(crate::env_var_processor::EnvVarProcessor::new(this, None))
                    }
                    None => {
                        return Err(Error::new(
                            ErrorKind::Other("Error".to_owned()),
                            "Class \"Symfony\\Component\\DependencyInjection\\EnvVarProcessor\" not found",
                        ));
                    }
                },
            }
        };
        if !has_prefix {
            prefix = "";
        }

        self.resolving.push(&env_name);
        let result = processor.get_env(prefix, local_name, &|n: &str| self.get_env(n));
        self.resolving.remove(&env_name);
        let value = result?;
        self.state()
            .env_cache
            .insert(name.to_owned(), value.clone());
        Ok(value)
    }

    /// `getService($registry, $id, $method, $load)`, for generated code.
    pub fn get_service(
        &self,
        registry: Option<Registry>,
        id: &str,
        method: Option<&str>,
        load: &Load,
    ) -> Result<Value> {
        if id == SERVICE_CONTAINER {
            return Ok(self.to_value());
        }
        if let Load::Error(message) = load {
            return Err(Error::runtime(message.clone()));
        }
        let Some(method) = method else {
            return Ok(match registry {
                Some(registry) => self.registry_get(registry, id).unwrap_or(Value::Null),
                None => Value::Null,
            });
        };
        let create = |c: &Self| match load {
            Load::File => c.load(method),
            _ => c.call_factory_method(method),
        };
        if let Some(registry) = registry {
            if let Some(service) = self.registry_get(registry, id) {
                return Ok(service);
            }
            return self.create(|| {
                let service = create(self)?;
                if !matches!(service, Value::Null) {
                    let mut state = self.state();
                    let map = match registry {
                        Registry::Services => &mut state.services,
                        Registry::Privates => &mut state.privates,
                    };
                    map.store(id, service.clone());
                }
                Ok(service)
            });
        }
        if *load == Load::Method {
            return self.call_factory_method(method);
        }
        let factory = {
            let state = self.state();
            state
                .factories
                .get(id)
                .or_else(|| state.private_factories.get(id))
                .cloned()
        };
        match factory {
            Some(factory) => factory(self),
            None => self.load(method),
        }
    }

    fn registry_get(&self, registry: Registry, id: &str) -> Option<Value> {
        let state = self.state();
        let map = match registry {
            Registry::Services => &state.services,
            Registry::Privates => &state.privates,
        };
        map.get(id).filter(|v| !matches!(v, Value::Null))
    }

    /// `trackForReset($instance, $resetMethods)`, for generated code.
    pub fn track_for_reset(&self, instance: Value, reset_methods: Vec<ResetMethod>) -> Value {
        if let Value::Object(object) = &instance {
            self.get_reset_map().insert(object, reset_methods);
        }
        instance
    }

    /// `getResetMap()`, for generated code.
    pub fn get_reset_map(&self) -> ResetMap {
        self.state()
            .reset_map
            .get_or_insert_with(ResetMap::new)
            .clone()
    }

    /// `$this->services[$id] ?? null`, for generated code.
    pub fn shared_service(&self, id: &str) -> Option<Value> {
        self.state().services.get(id)
    }

    /// `$this->services[$id] = $service`, for generated code.
    pub fn store_service(&self, id: &str, service: Value) -> Value {
        self.state().services.store(id, service.clone());
        service
    }

    /// `$this->privates[$id] ?? null`, for generated code.
    pub fn private_service(&self, id: &str) -> Option<Value> {
        self.state().privates.get(id)
    }

    /// `$this->privates[$id] = $service`, for generated code.
    pub fn store_private(&self, id: &str, service: Value) -> Value {
        self.state().privates.store(id, service.clone());
        service
    }

    /// `unset($this->services[$id])`, for generated code (a service
    /// whose setup failed).
    pub fn unset_service(&self, id: &str) {
        self.state().services.remove(id);
    }

    /// `unset($this->privates[$id])`, for generated code.
    pub fn unset_private(&self, id: &str) {
        self.state().privates.remove(id);
    }

    /// The ids in `$this->privates`.
    pub fn private_ids(&self) -> Vec<String> {
        self.state().privates.keys().map(str::to_owned).collect()
    }

    /// `$this->factories[$id] = $factory`, for generated code.
    pub fn set_factory(&self, id: &str, factory: ServiceFactory) {
        self.state().factories.insert(id, factory);
    }

    /// `$this->factories['service_container'][$id] = $factory`, for
    /// generated code.
    pub fn set_private_factory(&self, id: &str, factory: ServiceFactory) {
        self.state().private_factories.insert(id, factory);
    }

    /// `$this->syntheticIds`.
    pub fn is_synthetic_id(&self, id: &str) -> bool {
        self.synthetic_ids.contains(id)
    }

    /// `ReverseContainer`'s lookup: `array_search($service, $this->services,
    /// true) ?: array_search($service, $this->privates, true) ?: null`.
    pub(crate) fn find_service_id(&self, service: &Value) -> Option<String> {
        let state = self.state();
        state
            .services
            .id_of(service)
            .or_else(|| state.privates.id_of(service))
    }
}

impl ContainerInterface for Container {
    fn set(&self, id: &str, service: Option<Value>) -> Result<()> {
        Self::set(self, id, service)
    }

    fn get(&self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        Self::get(self, id, invalid_behavior)
    }

    fn has(&self, id: &str) -> bool {
        Self::has(self, id)
    }

    fn initialized(&self, id: &str) -> bool {
        Self::initialized(self, id)
    }

    fn get_parameter(&self, name: &str) -> Result<Value> {
        Self::get_parameter(self, name)
    }

    fn has_parameter(&self, name: &str) -> bool {
        Self::has_parameter(self, name)
    }

    fn all_parameters(&self) -> Result<PhpArray> {
        Ok(self.with_parameter_bag(|bag| bag.all().clone()))
    }

    fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        Self::set_parameter(self, name, value)
    }

    fn shutdown(&self) -> Result<()> {
        Self::shutdown(self)
    }

    fn as_container(&self) -> Option<&dyn ContainerProtected> {
        Some(self)
    }
}

impl ContainerProtected for Container {
    fn to_value(&self) -> Value {
        Self::to_value(self)
    }

    fn has_service(&self, id: &str) -> bool {
        self.state().services.contains_key(id)
    }

    fn has_private(&self, id: &str) -> bool {
        self.state()
            .privates
            .get(id)
            .is_some_and(|v| !matches!(v, Value::Null))
    }

    fn set_private(&self, id: &str, service: Option<Value>) {
        self.state()
            .privates
            .insert(id, service.unwrap_or_default());
    }

    fn set_factory(&self, id: &str, factory: Value) {
        let shown = id.to_owned();
        let call: ServiceFactory = Arc::new(move |container: &Self| {
            call_factory(
                &factory,
                container.to_value(),
                &shown,
                InvalidBehavior::Exception,
            )
        });
        let mut state = self.state();
        state.factories.insert(id, call.clone());
        state.private_factories.insert(id, call);
    }

    fn reset(&self) {
        Self::reset(self);
    }

    fn compile(&self) -> Result<()> {
        Self::compile(self)
    }

    fn is_compiled(&self) -> bool {
        Self::is_compiled(self)
    }

    fn get_service_ids(&self) -> Vec<String> {
        Self::get_service_ids(self)
    }

    fn get_removed_ids(&self) -> Vec<String> {
        Self::get_removed_ids(self)
    }

    fn find_service_id(&self, service: &Value) -> Option<String> {
        Self::find_service_id(self, service)
    }
}

/// `$factory($container, $id, $invalidBehavior)`: a factory set in
/// `$this->factories` by a subclass (a `\Closure`, or an object with
/// `__invoke()`).
pub(crate) fn call_factory(
    factory: &Value,
    container: Value,
    id: &str,
    invalid_behavior: InvalidBehavior,
) -> Result<Value> {
    let arguments = [
        container,
        Value::from(id),
        Value::Int(invalid_behavior.as_int()),
    ];
    match crate::closure::Closure::from_value(factory) {
        Some(closure) => closure.invoke(&arguments),
        None => crate::service_object::call_method(factory, "__invoke", &arguments),
    }
}

/// PSR-11's `get($id)`/`has($id)`.
impl psr_container::ContainerInterface for Container {
    fn get(&self, id: &[u8]) -> std::result::Result<Value, psr_container::Throwable> {
        let id = String::from_utf8_lossy(id);
        self.get_service_value(&id).map_err(|e| Arc::new(e) as _)
    }

    fn has(&self, id: &[u8]) -> bool {
        std::str::from_utf8(id).is_ok_and(|id| Self::has(self, id))
    }
}

/// Declares to `registry` the constructor of `Container`: `new
/// Container()`, an empty container (as a service, such as the
/// `.service_subscriber.fallback_container` of a container builder a test
/// gets services from). A parameter bag argument is not supported: it
/// must be `null`.
pub fn register_classes(registry: &mut crate::class_metadata::ClassRegistry) {
    for (interface, parents) in [
        ("Psr\\Container\\ContainerInterface", &[][..]),
        (
            crate::container_interface::CONTAINER_INTERFACE,
            &["Psr\\Container\\ContainerInterface"][..],
        ),
        (crate::service_object::RESET_INTERFACE, &[][..]),
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(
                crate::class_metadata::ClassMetadata::interface(interface).with_interfaces(parents),
            );
        }
    }
    let class = registry.class(CONTAINER_CLASS).map_or_else(
        || {
            crate::class_metadata::ClassMetadata::class(CONTAINER_CLASS).with_interfaces(&[
                crate::container_interface::CONTAINER_INTERFACE,
                crate::service_object::RESET_INTERFACE,
            ])
        },
        |c| (*c).clone(),
    );
    registry.add_class(class.with_constructor(|arguments| {
        let bag = arguments
            .get(&php2rs_compatibility_tools::value::Key::Int(0))
            .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::from("parameterBag")))
            .unwrap_or(&Value::Null);
        if !bag.is_null() {
            return Err(Error::logic(format!(
                "Creating an instance of \"{CONTAINER_CLASS}\" with a parameter bag is not supported; the bag must be null."
            )));
        }
        let container: Arc<dyn php2rs_compatibility_tools::value::value::PhpObject> = Container::new(None);
        Ok(Value::Object(container))
    }));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::service_locator::LocatorEntry;

    /// Answers `prefix|name`, or resolves `env(<name>)` again for `loop`.
    struct Echo(Arc<AtomicUsize>);

    impl EnvProcessor for Echo {
        fn get_env(
            &self,
            prefix: &str,
            name: &str,
            get_env: &dyn Fn(&str) -> Result<Value>,
        ) -> Result<Value> {
            self.0.fetch_add(1, Ordering::SeqCst);
            if name == "loop" {
                return get_env("echo:loop");
            }
            Ok(Value::from(format!("{prefix}|{name}")))
        }

        fn get_provided_types() -> Vec<(String, String)> {
            vec![("echo".to_owned(), "string".to_owned())]
        }
    }

    fn container_with_echo(calls: &Arc<AtomicUsize>) -> Arc<Container> {
        let c = Container::new(None);
        let echo: Arc<dyn EnvProcessor> = Arc::new(Echo(calls.clone()));
        let locator = ServiceLocator::new(vec![
            (
                "echo".to_owned(),
                LocatorEntry::new({
                    let echo = echo.clone();
                    move |_| Ok(EnvProcessorObject::value("Echo", echo.clone()))
                }),
            ),
            (
                "string".to_owned(),
                LocatorEntry::new(move |_| Ok(EnvProcessorObject::value("Echo", echo.clone()))),
            ),
        ]);
        c.set(ENV_VAR_PROCESSORS_LOCATOR, Some(locator.into_value()))
            .unwrap();
        c
    }

    #[test]
    fn get_env_routes_prefixes_and_caches() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = container_with_echo(&calls);
        assert!(
            c.get_env("echo:FOO")
                .unwrap()
                .identical(&Value::from("echo|FOO"))
        );
        // No prefix: the "string" processor, called with an empty prefix.
        assert!(c.get_env("FOO").unwrap().identical(&Value::from("|FOO")));
        assert!(c.get_env("FOO").unwrap().identical(&Value::from("|FOO")));
        assert_eq!(2, calls.load(Ordering::SeqCst));
        c.reset_env_cache();
        c.get_env("FOO").unwrap();
        assert_eq!(3, calls.load(Ordering::SeqCst));
    }

    #[test]
    fn get_env_detects_circular_references() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = container_with_echo(&calls);
        let e = c.get_env("echo:loop").unwrap_err();
        assert!(e.is(&ErrorKind::ParameterCircularReference));
        assert_eq!(vec!["env(echo:loop)".to_owned()], e.parameters());
    }

    #[test]
    fn get_env_with_the_default_processor() {
        let c = Container::new(None);
        let e = c.get_env("SYMFONY_RS_SURELY_NOT_SET").unwrap_err();
        assert_eq!(
            "Environment variable not found: \"SYMFONY_RS_SURELY_NOT_SET\".",
            e.message()
        );
        // The empty locator was set on the way.
        assert!(c.has(ENV_VAR_PROCESSORS_LOCATOR));
    }
}
