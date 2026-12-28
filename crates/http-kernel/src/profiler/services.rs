//! The constructors a container's class registry gives the profiler
//! services of `FrameworkBundle`'s `profiling.php` and `collectors.php`:
//! `profiler` (`new Profiler($storage, $logger)`, with the `add()` calls
//! `ProfilerPass` writes), `profiler.storage` (`FileProfilerStorage`),
//! `profiler_listener` and the data collectors of this crate.
//!
//! A data collector service is a [`CallableObject`] over a
//! [`CollectorService`]: the dispatcher calls its listener methods (the
//! request collector is an event subscriber, the router collector a
//! `kernel.controller` listener) and [`collector_of`] gives the
//! [`Collector`] the profiler adds. Other crates make their collectors'
//! services with [`collector_value`] and register the classes the storage
//! reads back with [`register_collector_class`].
//!
//! `.virtual_request_stack` is the request stack it decorates: a
//! `VirtualRequestStack` only differs for the virtual requests of the
//! console profiler, which is not ported.
//!
//! Upstream: symfony/http-kernel Profiler/ProfilerStateChecker.php

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_object;
use symfony_event_dispatcher::debug::TraceableEventDispatcher as BaseTraceableEventDispatcher;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, callable_of, full_dispatcher_of, source_of,
};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;

use super::collector::{
    Collector, ProfiledCollector, collector, collector_value as template_collector,
};
use super::file_profiler_storage::{CollectorFactory, FileProfilerStorage};
use super::profile::ProfileRef;
use super::profiler::Profiler;
use super::profiler_storage_interface::ProfilerStorageInterface;
use crate::controller::ResponseHandle;
use crate::data_collector::config_data_collector::{self, KernelInfo};
use crate::data_collector::event_data_collector::{
    EventDataCollector, EventDispatcherEntry, LazyDispatchers,
};
use crate::data_collector::logger_data_collector::LoggerDataCollector;
use crate::data_collector::router_data_collector::RouterDataCollector;
use crate::data_collector::{
    AjaxDataCollector, ConfigDataCollector, ExceptionDataCollector, MemoryDataCollector,
    RequestDataCollector, TimeDataCollector, ajax_data_collector, event_data_collector,
    exception_data_collector, memory_data_collector, router_data_collector, time_data_collector,
};
use crate::debug::services::StopwatchObject;
use crate::event::ControllerEvent;
use crate::exception::{Throwable, to_thrown};
use crate::profiler_listener::{ProfilerListener, ProfilerListenerTarget};
use crate::services::argument;

/// `Profiler::class`.
pub const PROFILER: &str = "Symfony\\Component\\HttpKernel\\Profiler\\Profiler";
/// `FileProfilerStorage::class`.
pub const FILE_PROFILER_STORAGE: &str =
    "Symfony\\Component\\HttpKernel\\Profiler\\FileProfilerStorage";
/// `ProfilerListener::class`.
pub const PROFILER_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\ProfilerListener";
/// `ProfilerStateChecker::class`.
pub const PROFILER_STATE_CHECKER: &str =
    "Symfony\\Component\\HttpKernel\\Profiler\\ProfilerStateChecker";
/// `VirtualRequestStack::class`.
pub const VIRTUAL_REQUEST_STACK: &str =
    "Symfony\\Component\\HttpKernel\\Debug\\VirtualRequestStack";

/// `DataCollectorInterface::class`.
pub const DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface";
/// `LateDataCollectorInterface::class`.
pub const LATE_DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\LateDataCollectorInterface";
/// `ResetInterface::class`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// The collector classes the storages read back, by lower-case class.
static COLLECTOR_CLASSES: Mutex<BTreeMap<String, CollectorFactory>> = Mutex::new(BTreeMap::new());

/// Lets every `FileProfilerStorage` a container makes read collectors of
/// `class` back from their `__serialize()` data.
pub fn register_collector_class(class: &str, factory: CollectorFactory) {
    COLLECTOR_CLASSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), factory);
}

fn container_error(e: &crate::exception::Throwable) -> Error {
    crate::services::container_error(e)
}

/// `TypeError`: the argument is not of the type the constructor
/// declares.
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

/// A profiler storage as a PHP object.
#[derive(Clone)]
pub struct ProfilerStorageObject(pub Arc<dyn ProfilerStorageInterface>);

impl fmt::Debug for ProfilerStorageObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ProfilerStorageObject")
            .field(&self.0.class())
            .finish()
    }
}

impl ProfilerStorageObject {
    /// The storage a PHP value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn ProfilerStorageInterface>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for ProfilerStorageObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(
            "Symfony\\Component\\HttpKernel\\Profiler\\ProfilerStorageInterface",
        )
    }
}

/// `Profile::class`.
pub const PROFILE: &str = "Symfony\\Component\\HttpKernel\\Profiler\\Profile";

/// A `Profile` as a PHP object (what `KernelBrowser::getProfile()`
/// gives, and the `profile` of the profiler's templates), with the getters
/// that the templates call.
#[derive(Clone)]
pub struct ProfileObject(pub ProfileRef);

impl fmt::Debug for ProfileObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ProfileObject")
            .field(&self.0.get_token())
            .finish()
    }
}

impl ProfileObject {
    /// The profile a PHP value holds.
    pub fn of(value: &Value) -> Option<ProfileRef> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for ProfileObject {
    fn class(&self) -> &str {
        PROFILE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "getToken",
            "getParent",
            "getIp",
            "getMethod",
            "getUrl",
            "getTime",
            "getStatusCode",
            "getChildren",
            "getChildByToken",
            "getCollector",
            "getCollectors",
        ]
        .map(str::to_owned)
        .into()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let string = |value: Option<PhpString>| value.map_or(Value::Null, Value::String);
        let profile = |value: ProfileRef| Value::new_object(Self(value));
        let argument = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "gettoken" => Value::from(self.0.get_token()),
            "getparent" => self.0.get_parent().map_or(Value::Null, profile),
            "getip" => string(self.0.get_ip()),
            "getmethod" => string(self.0.get_method()),
            "geturl" => string(self.0.get_url()),
            "gettime" => Value::Int(self.0.get_time()),
            "getstatuscode" => self.0.get_status_code().map_or(Value::Null, Value::Int),
            "getchildren" => Value::Array(PhpArray::list(
                self.0.get_children().into_iter().map(profile),
            )),
            "getchildbytoken" => self
                .0
                .get_child_by_token(&argument())
                .map_or(Value::Null, profile),
            "getcollector" => match self.0.get_collector(&argument()) {
                Ok(collector) => template_collector(collector),
                Err(e) => return Some(Err(to_thrown(&*e))),
            },
            "getcollectors" => {
                let mut collectors = PhpArray::new();
                for (name, collector) in self.0.get_collectors() {
                    collectors.insert(name.as_str(), template_collector(collector));
                }
                Value::Array(collectors)
            }
            _ => return None,
        }))
    }
}

/// A `Profiler` as a PHP object.
#[derive(Debug, Clone)]
pub struct ProfilerObject(pub Arc<Mutex<Profiler>>);

impl ProfilerObject {
    /// The profiler a PHP value holds.
    pub fn of(value: &Value) -> Option<Arc<Mutex<Profiler>>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Profiler> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for ProfilerObject {
    fn class(&self) -> &str {
        PROFILER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(RESET_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        ["add", "enable", "disable", "isEnabled", "reset", "has"]
            .iter()
            .map(|&m| m.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "add" => {
                let value = arguments.first().cloned().unwrap_or_default();
                let Some(collector) = collector_of(&value) else {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{PROFILER}::add(): Argument #1 ($collector) must be of type {DATA_COLLECTOR_INTERFACE}, {} given",
                            value.debug_type()
                        ),
                        0,
                    )));
                };
                self.lock().add(collector);
                Value::Null
            }
            "enable" => {
                self.lock().enable();
                Value::Null
            }
            "disable" => {
                self.lock().disable();
                Value::Null
            }
            "isenabled" => Value::Bool(self.lock().is_enabled()),
            "reset" => {
                self.lock().reset();
                Value::Null
            }
            "has" => {
                let name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                Value::Bool(self.lock().has(&name))
            }
            _ => return None,
        }))
    }
}

/// What a collector service does with an event its listener method gets.
pub type EventHandler = Arc<
    dyn Fn(
            &mut dyn ProfiledCollector,
            &str,
            &mut dyn EventObject,
        ) -> std::result::Result<(), symfony_event_dispatcher::Throwable>
        + Send
        + Sync,
>;

/// A data collector service: the collector, and the listener methods the
/// dispatcher calls on it.
pub struct CollectorService {
    class: &'static str,
    collector: Collector,
    events: Vec<(&'static str, Subscription)>,
    handler: Option<EventHandler>,
}

impl fmt::Debug for CollectorService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CollectorService")
            .field(&self.class)
            .finish()
    }
}

impl CollectorService {
    /// The collector it holds.
    pub fn collector(&self) -> &Collector {
        &self.collector
    }
}

impl Callable for CollectorService {
    fn class(&self) -> &'static str {
        self.class
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        let Some(handler) = &self.handler else {
            return Err(UndefinedMethod::error(self.class, method));
        };
        let mut collector = self
            .collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        handler(&mut **collector, method, event)
    }
}

impl EventSubscriber for CollectorService {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        self.events.clone()
    }
}

/// A collector's service object: an instance of `class` and of
/// `interfaces` (with `DataCollectorInterface` and `ResetInterface`),
/// with `reset()` and `getName()`; `events` and `handler` make it an
/// event subscriber, `handler` alone a listener.
pub fn collector_value(
    class: &'static str,
    collector: Collector,
    interfaces: &'static [&'static str],
    events: Vec<(&'static str, Subscription)>,
    handler: Option<EventHandler>,
) -> Value {
    let methods = Arc::clone(&collector);
    let subscriber = !events.is_empty();
    let service = Arc::new(CollectorService {
        class,
        collector,
        events,
        handler,
    });
    let object = if subscriber {
        CallableObject::subscriber(service)
    } else {
        CallableObject::new(service)
    };
    object
        .with_interfaces(interfaces)
        .with_methods(&["reset", "getName"], move |name, _| {
            let mut collector = methods.lock().unwrap_or_else(PoisonError::into_inner);
            match name.to_ascii_lowercase().as_str() {
                "reset" => {
                    collector.reset();
                    Some(Ok(Value::Null))
                }
                "getname" => Some(Ok(Value::from(collector.get_name()))),
                _ => None,
            }
        })
        .into_value()
}

/// The collector of a collector service.
pub fn collector_of(value: &Value) -> Option<Collector> {
    let object = callable_of(value)?;
    let service = object.downcast_ref::<CollectorService>()?;
    Some(Arc::clone(&service.collector))
}

/// The interfaces of a collector service.
pub const COLLECTOR: &[&str] = &[DATA_COLLECTOR_INTERFACE, RESET_INTERFACE];
/// The interfaces of a late collector service.
pub const LATE_COLLECTOR: &[&str] = &[
    DATA_COLLECTOR_INTERFACE,
    RESET_INTERFACE,
    LATE_DATA_COLLECTOR_INTERFACE,
];

/// The kernel as a PHP value (the `kernel` service), called by its
/// methods.
struct KernelValue(Value);

impl KernelValue {
    fn call(&self, name: &str) -> Value {
        self.0
            .as_object()
            .and_then(|o| o.call_method(name, &[]))
            .and_then(std::result::Result::ok)
            .unwrap_or_default()
    }
}

impl time_data_collector::StartTime for KernelValue {
    fn get_start_time(&self) -> f64 {
        php2rs_compatibility_tools::value::numeric::float_cast(&self.call("getStartTime"))
    }
}

impl KernelInfo for KernelValue {
    fn environment(&self) -> String {
        self.call("getEnvironment")
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned())
    }

    fn debug(&self) -> bool {
        self.call("isDebug").is_truthy()
    }

    fn bundles(&self) -> Vec<(String, String)> {
        match self.call("getBundles") {
            Value::Array(bundles) => bundles
                .iter()
                .filter_map(|(name, bundle)| {
                    let class = bundle.as_object()?.class().to_string();
                    Some((String::from_utf8_lossy(&name.bytes()).into_owned(), class))
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// `new Profiler($storage, $logger, $enabled)`.
fn construct_profiler(arguments: &PhpArray) -> Result<Value> {
    let storage_value = argument(arguments, 0, "storage");
    let storage = ProfilerStorageObject::of(&storage_value).ok_or_else(|| {
        type_error(
            PROFILER,
            0,
            "storage",
            "Symfony\\Component\\HttpKernel\\Profiler\\ProfilerStorageInterface",
            &storage_value,
        )
    })?;
    let logger = logger_of(&argument(arguments, 1, "logger"));
    let enabled = match argument(arguments, 2, "enabled") {
        Value::Null => true,
        enabled => enabled.is_truthy(),
    };
    Ok(Value::new_object(ProfilerObject(Arc::new(Mutex::new(
        Profiler::new(storage, logger, enabled),
    )))))
}

/// `new FileProfilerStorage($dsn)`, reading back the registered collector
/// classes.
fn construct_file_profiler_storage(arguments: &PhpArray) -> Result<Value> {
    let dsn = argument(arguments, 0, "dsn")
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned());
    let mut storage = FileProfilerStorage::new(&dsn).map_err(|e| container_error(&e))?;
    for (class, factory) in COLLECTOR_CLASSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
    {
        storage = storage.with_collector_class(class, Arc::clone(factory));
    }
    Ok(Value::new_object(ProfilerStorageObject(Arc::new(storage))))
}

/// The strings of a list.
fn strings(list: &Value) -> Vec<PhpString> {
    match list {
        Value::Array(list) => list.values().filter_map(Value::to_php_string).collect(),
        _ => Vec::new(),
    }
}

/// The lazy `.lazy_profiler` service: the profiler is made at the
/// listener's first use of it.
struct LazyProfiler(Value);

impl LazyProfiler {
    fn profiler(&self) -> std::result::Result<Arc<Mutex<Profiler>>, Throwable> {
        let value = service_object::initialize_lazy_object(&self.0)
            .map_err(|e| Arc::new(e) as Throwable)?;
        ProfilerObject::of(&value).ok_or_else(|| {
            Arc::new(type_error(
                PROFILER_LISTENER,
                0,
                "profiler",
                PROFILER,
                &value,
            )) as Throwable
        })
    }
}

impl ProfilerListenerTarget for LazyProfiler {
    // A profiler that cannot be made fails when it collects.
    fn enable(&self) {
        if let Ok(profiler) = self.profiler() {
            ProfilerListenerTarget::enable(&*profiler);
        }
    }

    fn disable(&self) {
        if let Ok(profiler) = self.profiler() {
            ProfilerListenerTarget::disable(&*profiler);
        }
    }

    fn collect(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
        exception: Option<&Throwable>,
    ) -> std::result::Result<Option<ProfileRef>, Throwable> {
        ProfilerListenerTarget::collect(&*self.profiler()?, request, response, exception)
    }

    fn save_profile(&self, profile: &ProfileRef) -> std::result::Result<bool, Throwable> {
        ProfilerListenerTarget::save_profile(&*self.profiler()?, profile)
    }
}

/// `new ProfilerListener($profiler, $requestStack, $matcher,
/// $onlyException, $onlyMainRequests, $collectParameter, $excludedPaths,
/// $excludedHttpCodes)`; a request matcher is not ported.
fn construct_profiler_listener(arguments: &PhpArray) -> Result<Value> {
    let profiler_value = argument(arguments, 0, "profiler");
    let profiler: Arc<dyn ProfilerListenerTarget> =
        if service_object::is_lazy_object(&profiler_value) {
            Arc::new(LazyProfiler(profiler_value))
        } else {
            ProfilerObject::of(&profiler_value).ok_or_else(|| {
                type_error(PROFILER_LISTENER, 0, "profiler", PROFILER, &profiler_value)
            })?
        };
    let stack_value = argument(arguments, 1, "requestStack");
    let request_stack = RequestStackObject::stack(&stack_value).ok_or_else(|| {
        type_error(
            PROFILER_LISTENER,
            1,
            "requestStack",
            "Symfony\\Component\\HttpFoundation\\RequestStack",
            &stack_value,
        )
    })?;
    if !argument(arguments, 2, "matcher").is_null() {
        return Err(Error::logic(
            "A ProfilerListener request matcher is not ported.".to_owned(),
        ));
    }
    let collect_parameter = match argument(arguments, 5, "collectParameter") {
        Value::Null => None,
        parameter => parameter
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned()),
    };
    let listener = ProfilerListener::new(
        profiler,
        request_stack,
        None,
        argument(arguments, 3, "onlyException").is_truthy(),
        argument(arguments, 4, "onlyMainRequests").is_truthy(),
        collect_parameter,
    )
    .with_exclusions(
        &strings(&argument(arguments, 6, "excludedPaths")),
        &match argument(arguments, 7, "excludedHttpCodes") {
            Value::Array(codes) => codes
                .iter()
                .map(|(code, paths)| (code.as_int().unwrap_or(0), strings(paths)))
                .collect(),
            _ => Vec::new(),
        },
    )
    .map_err(|e| container_error(&e))?;
    let listener = Arc::new(listener);
    let reset = Arc::clone(&listener);
    Ok(CallableObject::subscriber(listener)
        .with_interfaces(&[RESET_INTERFACE])
        .with_methods(&["reset"], move |_, _| {
            reset.reset();
            Some(Ok(Value::Null))
        })
        .into_value())
}

/// `new RequestDataCollector($requestStack)`: also the
/// `kernel.controller` and `kernel.response` subscriber.
fn construct_request_data_collector(arguments: &PhpArray) -> Value {
    let request_stack = RequestStackObject::stack(&argument(arguments, 0, "requestStack"));
    let handler: EventHandler = Arc::new(|collector, method, event| {
        match method {
            "onKernelController" => {
                if let (Some(collector), Some(event)) = (
                    collector
                        .as_any_mut()
                        .downcast_mut::<RequestDataCollector>(),
                    event.downcast_ref::<ControllerEvent>(),
                ) {
                    collector.on_kernel_controller(event);
                }
            }
            "onKernelResponse" => {
                if let (Some(collector), Some(event)) = (
                    collector
                        .as_any_mut()
                        .downcast_mut::<RequestDataCollector>(),
                    event.downcast_ref::<crate::event::ResponseEvent>(),
                ) {
                    collector.on_kernel_response(event);
                }
            }
            other => {
                return Err(UndefinedMethod::error(RequestDataCollector::CLASS, other));
            }
        }
        Ok(())
    });
    let events = RequestDataCollector::get_subscribed_events().to_vec();
    collector_value(
        RequestDataCollector::CLASS,
        collector(Box::new(RequestDataCollector::new(request_stack))),
        &[
            DATA_COLLECTOR_INTERFACE,
            RESET_INTERFACE,
            LATE_DATA_COLLECTOR_INTERFACE,
            "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface",
        ],
        events,
        Some(handler),
    )
}

/// `new ProfilerStateChecker($container, $defaultEnabled)`, with
/// `isProfilerEnabled()` (`$this->container->get('profiler')?->isEnabled()
/// ?? $this->defaultEnabled`) and `isProfilerDisabled()`.
fn construct_profiler_state_checker(arguments: &PhpArray) -> Value {
    let container = argument(arguments, 0, "container");
    let default_enabled = argument(arguments, 1, "defaultEnabled").is_truthy();
    let is_enabled = move || -> Result<bool> {
        let profiler = match container.as_object() {
            Some(container) => container
                .call_method("get", &[Value::from("profiler")])
                .transpose()
                .map_err(|e| {
                    Error::new(
                        ErrorKind::Other(e.class.clone()),
                        e.message.to_string_lossy().into_owned(),
                    )
                })?
                .unwrap_or_default(),
            None => Value::Null,
        };
        Ok(match profiler.as_object() {
            Some(profiler) => match profiler.call_method("isEnabled", &[]) {
                Some(Ok(Value::Null)) | None => default_enabled,
                Some(Ok(enabled)) => enabled.is_truthy(),
                Some(Err(e)) => {
                    return Err(Error::new(
                        ErrorKind::Other(e.class.clone()),
                        e.message.to_string_lossy().into_owned(),
                    ));
                }
            },
            None => default_enabled,
        })
    };
    let is_enabled = Arc::new(is_enabled);
    let disabled = Arc::clone(&is_enabled);
    symfony_dependency_injection::ServiceObject::new(PROFILER_STATE_CHECKER)
        .method("isProfilerEnabled", move |_, _| {
            is_enabled().map(Value::Bool)
        })
        .method("isProfilerDisabled", move |_, _| {
            disabled().map(|enabled| Value::Bool(!enabled))
        })
        .into_value()
}

/// The constructor of a collector service, by class.
type Constructor = fn(&PhpArray) -> Result<Value>;

/// Gives `class` the constructor `constructor`, keeping the metadata the
/// registry has.
fn add(registry: &mut ClassRegistry, class: &str, constructor: Constructor) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares the collector classes of this crate to the storages.
fn register_collector_classes() {
    register_collector_class(
        crate::console::command_data_collector::CLASS,
        Arc::new(|data| Box::new(crate::console::CommandDataCollector::from_serialized(data))),
    );
    register_collector_class(
        ajax_data_collector::CLASS,
        Arc::new(|data| Box::new(AjaxDataCollector::from_serialized(data))),
    );
    register_collector_class(
        config_data_collector::CLASS,
        Arc::new(|data| Box::new(ConfigDataCollector::from_serialized(data))),
    );
    register_collector_class(
        memory_data_collector::CLASS,
        Arc::new(|data| Box::new(MemoryDataCollector::from_serialized(data))),
    );
    register_collector_class(
        time_data_collector::CLASS,
        Arc::new(|data| Box::new(TimeDataCollector::from_serialized(data))),
    );
    register_collector_class(
        exception_data_collector::CLASS,
        Arc::new(|data| Box::new(ExceptionDataCollector::from_serialized(data))),
    );
    register_collector_class(
        LoggerDataCollector::CLASS,
        Arc::new(|data| Box::new(LoggerDataCollector::from_serialized(data))),
    );
    register_collector_class(
        event_data_collector::CLASS,
        Arc::new(|data| Box::new(EventDataCollector::from_serialized(data))),
    );
    register_collector_class(
        router_data_collector::CLASS,
        Arc::new(|data| {
            Box::new(RouterDataCollector::from_serialized(
                router_data_collector::CLASS,
                data,
            ))
        }),
    );
    register_collector_class(
        RequestDataCollector::CLASS,
        Arc::new(|data| {
            let mut collector = RequestDataCollector::default();
            collector.base.unserialize(data);
            Box::new(collector)
        }),
    );
}

/// Declares the profiler service constructors to `registry`, and the
/// collector classes of this crate to the storages.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_collector_classes();
    add(registry, PROFILER, construct_profiler);
    add(
        registry,
        FILE_PROFILER_STORAGE,
        construct_file_profiler_storage,
    );
    add(registry, PROFILER_LISTENER, construct_profiler_listener);
    add(registry, PROFILER_STATE_CHECKER, |arguments| {
        Ok(construct_profiler_state_checker(arguments))
    });
    add(registry, VIRTUAL_REQUEST_STACK, |arguments| {
        Ok(argument(arguments, 0, "decorated"))
    });
    add(registry, ajax_data_collector::CLASS, |_| {
        Ok(collector_value(
            ajax_data_collector::CLASS,
            collector(Box::new(AjaxDataCollector::new())),
            COLLECTOR,
            Vec::new(),
            None,
        ))
    });
    add(registry, memory_data_collector::CLASS, |_| {
        Ok(collector_value(
            memory_data_collector::CLASS,
            collector(Box::new(MemoryDataCollector::new())),
            LATE_COLLECTOR,
            Vec::new(),
            None,
        ))
    });
    add(registry, exception_data_collector::CLASS, |_| {
        Ok(collector_value(
            exception_data_collector::CLASS,
            collector(Box::new(ExceptionDataCollector::new())),
            COLLECTOR,
            Vec::new(),
            None,
        ))
    });
    add(registry, time_data_collector::CLASS, |arguments| {
        let kernel = match argument(arguments, 0, "kernel") {
            Value::Null => None,
            kernel => {
                Some(Arc::new(KernelValue(kernel)) as Arc<dyn time_data_collector::StartTime>)
            }
        };
        let stopwatch = StopwatchObject::of(&argument(arguments, 1, "stopwatch"));
        Ok(collector_value(
            time_data_collector::CLASS,
            collector(Box::new(TimeDataCollector::new(kernel, stopwatch))),
            LATE_COLLECTOR,
            Vec::new(),
            None,
        ))
    });
    add(registry, RequestDataCollector::CLASS, |arguments| {
        Ok(construct_request_data_collector(arguments))
    });
    add(registry, config_data_collector::CLASS, |_| {
        Ok(config_collector_value(ConfigDataCollector::new()))
    });
    add(registry, LoggerDataCollector::CLASS, |arguments| {
        Ok(construct_logger_data_collector(arguments))
    });
    add(
        registry,
        event_data_collector::CLASS,
        construct_event_data_collector,
    );
    add(
        registry,
        crate::console::command_data_collector::CLASS,
        |_| {
            Ok(collector_value(
                crate::console::command_data_collector::CLASS,
                collector(Box::new(crate::console::CommandDataCollector::new())),
                COLLECTOR,
                Vec::new(),
                None,
            ))
        },
    );
    add(registry, router_data_collector::CLASS, |_| {
        Ok(router_collector_value(RouterDataCollector::new()))
    });
}

/// `new LoggerDataCollector($logger, $containerPathPrefix, $requestStack)`.
fn construct_logger_data_collector(arguments: &PhpArray) -> Value {
    let logger = crate::log::debug_logger_of(&argument(arguments, 0, "logger"));
    let prefix = match argument(arguments, 1, "containerPathPrefix") {
        Value::Null => None,
        prefix => Some(
            prefix
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned()),
        ),
    };
    let request_stack = RequestStackObject::stack(&argument(arguments, 2, "requestStack"));
    collector_value(
        LoggerDataCollector::CLASS,
        collector(Box::new(LoggerDataCollector::new(
            logger,
            prefix,
            request_stack,
        ))),
        LATE_COLLECTOR,
        Vec::new(),
        None,
    )
}

/// One dispatcher of `EventDataCollector`'s `$dispatchers`: a
/// `TraceableEventDispatcher` made by this crate, or another one.
fn event_dispatcher_entry(value: &Value) -> Option<EventDispatcherEntry> {
    if let Some(traceable) = source_of(value).and_then(|source| {
        source
            .downcast::<BaseTraceableEventDispatcher<Arc<dyn EventDispatcherInterface>>>()
            .ok()
    }) {
        return Some(EventDispatcherEntry::Traceable(traceable));
    }
    full_dispatcher_of(value).map(EventDispatcherEntry::Other)
}

/// `new EventDataCollector($dispatchers, $requestStack)`: `$dispatchers`
/// is the `event_dispatcher.dispatcher` services by name.
fn construct_event_data_collector(arguments: &PhpArray) -> Result<Value> {
    let class = event_data_collector::CLASS;
    let dispatchers_value = argument(arguments, 0, "dispatchers");
    let name = |key: &Value| {
        key.to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned())
    };
    let entries = move |pairs: Vec<(Value, Value)>| {
        pairs
            .iter()
            .filter_map(|(key, dispatcher)| Some((name(key), event_dispatcher_entry(dispatcher)?)))
            .collect::<Vec<_>>()
    };
    let request_stack = RequestStackObject::stack(&argument(arguments, 1, "requestStack"));
    let event_collector = if symfony_dependency_injection::object::downcast::<RewindableGenerator>(
        &dispatchers_value,
    )
    .is_some()
    {
        // The container cannot give the iterator's services while it makes
        // this one: they are walked at each use, as PHP does.
        let lazy: LazyDispatchers = Arc::new(move || {
            symfony_dependency_injection::object::downcast::<RewindableGenerator>(
                &dispatchers_value,
            )
            .map_or_else(Vec::new, |generator| {
                entries(generator.get_iterator().filter_map(Result::ok).collect())
            })
        });
        EventDataCollector::with_lazy_dispatchers(lazy, request_stack)
    } else if let Some(array) = dispatchers_value.as_array() {
        let pairs = array
            .iter()
            .map(|(key, value)| (Value::from(key.clone()), value.clone()))
            .collect();
        EventDataCollector::new(entries(pairs), request_stack, None)
    } else if let Some(entry) = event_dispatcher_entry(&dispatchers_value) {
        EventDataCollector::with_dispatcher(entry, request_stack, None)
    } else {
        return Err(type_error(
            class,
            0,
            "dispatchers",
            "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface|iterable",
            &dispatchers_value,
        ));
    };
    Ok(collector_value(
        class,
        collector(Box::new(event_collector)),
        LATE_COLLECTOR,
        Vec::new(),
        None,
    ))
}

/// A `RouterDataCollector` service: also the `kernel.controller`
/// listener (`onKernelController`).
pub fn router_collector_value(router: RouterDataCollector) -> Value {
    let class = router.class_name();
    let handler: EventHandler = Arc::new(move |collector, method, event| {
        if method != "onKernelController" {
            return Err(UndefinedMethod::error(class, method));
        }
        if let (Some(collector), Some(event)) = (
            collector.as_any_mut().downcast_mut::<RouterDataCollector>(),
            event.downcast_ref::<ControllerEvent>(),
        ) {
            collector.on_kernel_controller(event);
        }
        Ok(())
    });
    collector_value(
        class,
        collector(Box::new(router)),
        COLLECTOR,
        Vec::new(),
        Some(handler),
    )
}

/// The other methods of a collector service: by name, called with the
/// collector and the arguments; `None` for a method it does not have.
pub type CollectorMethod = Arc<
    dyn Fn(&str, &[Value], &mut dyn ProfiledCollector) -> Option<std::result::Result<Value, Thrown>>
        + Send
        + Sync,
>;

/// A collector's service object, as [`collector_value`] makes it (no
/// events), with `reset()`, `getName()` and the methods `names`, which
/// `call` calls.
pub fn collector_value_with_methods(
    class: &'static str,
    collector: Collector,
    interfaces: &'static [&'static str],
    names: &[&str],
    call: CollectorMethod,
) -> Value {
    let base = collector_value(class, Arc::clone(&collector), interfaces, Vec::new(), None);
    let Some(callable) = base
        .as_object()
        .and_then(|object| object.downcast_ref::<CallableObject>())
        .cloned()
    else {
        return base;
    };
    let mut all = vec!["reset", "getName"];
    all.extend_from_slice(names);
    callable
        .with_methods(&all, move |name, arguments| {
            let mut collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
            match name.to_ascii_lowercase().as_str() {
                "reset" => {
                    collector.reset();
                    Some(Ok(Value::Null))
                }
                "getname" => Some(Ok(Value::from(collector.get_name()))),
                _ => call(name, arguments, &mut **collector),
            }
        })
        .into_value()
}

/// The `data_collector.config` service: with `setKernel()`.
fn config_collector_value(config: ConfigDataCollector) -> Value {
    collector_value_with_methods(
        config_data_collector::CLASS,
        collector(Box::new(config)),
        LATE_COLLECTOR,
        &["setKernel"],
        Arc::new(|name, arguments, collector| {
            if !name.eq_ignore_ascii_case("setKernel") {
                return None;
            }
            let kernel = arguments.first().cloned().unwrap_or_default();
            if let Some(config) = collector.as_any_mut().downcast_mut::<ConfigDataCollector>() {
                config.set_kernel(Arc::new(KernelValue(kernel)));
            }
            Some(Ok(Value::Null))
        }),
    )
}
