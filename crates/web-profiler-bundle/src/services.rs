//! The constructors of the services `WebProfilerBundle` defines
//! (`Resources/config/profiler.php` and `toolbar.php`), for the container:
//! the profiler, router and exception panel controllers, the CSP handler
//! and its nonce generator, the two Twig extensions, the HTML dumper of
//! `WebProfilerExtension`, `FileLinkFormatter::generateUrlFormat()` and the
//! toolbar listener; and the extension's `Configuration` class.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "Twig extensions are Rc (one environment per thread)"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::{Result, service_object};
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_event_dispatcher::dependency_injection::{CallableObject, subscription_value};
use symfony_http_kernel::data_collector::DumpDataCollector;
use symfony_http_kernel::profiler::services::{ProfilerObject, collector_of};
use symfony_http_kernel::services::{ErrorRendererObject, FileLinkFormatterObject, argument};
use symfony_routing::route_collection::RouteCollectionObject;
use symfony_routing::url_matcher::ExpressionLanguageProviderObject;
use symfony_twig_bridge::event_listener::template_attribute_listener::TemplateRenderer;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject};
use symfony_twig_bundle::bridge_services::ServiceUrlGenerator;
use symfony_var_dumper::dumper::html_dumper::HtmlDumper;
use twig::extension::Extension;

use crate::controller::profiler_controller::{ProfilerService, TwigService};
use crate::controller::{ExceptionPanelController, ProfilerController, RouterController};
use crate::csp::content_security_policy_handler::{
    ContentSecurityPolicyHandler, CspHandlerInterface,
};
use crate::csp::nonce_generator::{NonceGenerator, NonceGeneratorInterface};
use crate::event_listener::profiler_link_log_listener::{self, ProfilerLinkLogListener};
use crate::event_listener::web_debug_toolbar_listener::{
    self, DumpNonceTarget, Options, SharedUrlGenerator, WebDebugToolbarListener,
};
use crate::profiler::code_extension::{CodeExtension, FileLinkFormat};
use crate::twig::web_profiler_extension::{ResetSignal, WebProfilerExtension};
use crate::views::declare_constants;

/// `ProfilerController::class`.
pub const PROFILER_CONTROLLER: &str = crate::controller::profiler_controller::CLASS;
/// `RouterController::class`.
pub const ROUTER_CONTROLLER: &str = crate::controller::router_controller::CLASS;
/// `ExceptionPanelController::class`.
pub const EXCEPTION_PANEL_CONTROLLER: &str = crate::controller::exception_panel_controller::CLASS;
/// `ContentSecurityPolicyHandler::class`.
pub const CSP_HANDLER: &str = crate::csp::content_security_policy_handler::CLASS;
/// `NonceGenerator::class`.
pub const NONCE_GENERATOR: &str = crate::csp::nonce_generator::CLASS;
/// `WebProfilerExtension::class` (Twig).
pub const WEB_PROFILER_EXTENSION: &str = WebProfilerExtension::CLASS;
/// `CodeExtension::class`.
pub const CODE_EXTENSION: &str = CodeExtension::CLASS;
/// `FileLinkFormatter::class`.
pub const FILE_LINK_FORMATTER: &str = symfony_http_kernel::services::FILE_LINK_FORMATTER;
/// `HtmlDumper::class`.
pub const HTML_DUMPER: &str = "Symfony\\Component\\VarDumper\\Dumper\\HtmlDumper";
/// `WebDebugToolbarListener::class`.
pub const TOOLBAR_LISTENER: &str = web_debug_toolbar_listener::CLASS;

/// `ProfilerLinkLogListener::class`.
pub const LINK_LOG_LISTENER: &str = profiler_link_log_listener::CLASS;

const CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\Config\\Definition\\ConfigurationInterface";
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

/// A PHP method of a [`ServiceObject`]: the service, the method's name
/// and its arguments.
pub type MethodCall<T> = fn(&T, &str, &[Value]) -> Option<Result<Value, Thrown>>;

/// A service whose Rust value is `T`: what a constructor gives and
/// another constructor takes.
pub struct ServiceObject<T: ?Sized> {
    class: &'static str,
    /// The Rust service.
    pub service: Arc<T>,
    methods: &'static [&'static str],
    call: Option<MethodCall<T>>,
}

impl<T: ?Sized> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ServiceObject").field(&self.class).finish()
    }
}

impl<T: ?Sized + Send + Sync + 'static> ServiceObject<T> {
    /// The service as a value of class `class`.
    pub fn value(class: &'static str, service: Arc<T>) -> Value {
        Value::new_object(Self {
            class,
            service,
            methods: &[],
            call: None,
        })
    }

    /// The service as a value of class `class` with the PHP methods
    /// `methods`, which `call` runs.
    pub fn with_methods(
        class: &'static str,
        service: Arc<T>,
        methods: &'static [&'static str],
        call: MethodCall<T>,
    ) -> Value {
        Value::new_object(Self {
            class,
            service,
            methods,
            call: Some(call),
        })
    }

    /// The service a value holds.
    pub fn of(value: &Value) -> Option<Arc<T>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.service))
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        self.methods.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let call = self.call?;
        let method = self.methods.iter().find(|m| m.eq_ignore_ascii_case(name))?;
        call(&self.service, method, arguments)
    }
}

/// A `TypeError` of the container, for argument `position` (from 0) of
/// `class::__construct()`.
fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `?Profiler $profiler`.
fn profiler(
    class: &str,
    arguments: &PhpArray,
    position: i64,
) -> Result<Option<Arc<dyn ProfilerService>>> {
    match argument(arguments, position, "profiler") {
        Value::Null => Ok(None),
        given => ProfilerObject::of(&given)
            .map(|p| Some(p as Arc<dyn ProfilerService>))
            .ok_or_else(|| {
                type_error(
                    class,
                    position,
                    "profiler",
                    "?Symfony\\Component\\HttpKernel\\Profiler\\Profiler",
                    &given,
                )
            }),
    }
}

/// `Environment $twig`.
fn twig(class: &str, arguments: &PhpArray, position: i64) -> Result<Arc<dyn TwigService>> {
    let given = argument(arguments, position, "twig");
    EnvironmentObject::of(&given)
        .map(|twig| twig as Arc<dyn TwigService>)
        .ok_or_else(|| type_error(class, position, "twig", "Twig\\Environment", &given))
}

/// `?ContentSecurityPolicyHandler $cspHandler`.
fn csp_handler(
    class: &str,
    arguments: &PhpArray,
    position: i64,
) -> Result<Option<Arc<dyn CspHandlerInterface>>> {
    match argument(arguments, position, "cspHandler") {
        Value::Null => Ok(None),
        given => ServiceObject::<ContentSecurityPolicyHandler>::of(&given)
            .map(|h| Some(h as Arc<dyn CspHandlerInterface>))
            .ok_or_else(|| {
                type_error(
                    class,
                    position,
                    "cspHandler",
                    &format!("?{CSP_HANDLER}"),
                    &given,
                )
            }),
    }
}

/// `?UrlGeneratorInterface $generator`: the router service's
/// `generate()`.
fn url_generator(value: Value) -> SharedUrlGenerator {
    Arc::new(ServiceUrlGenerator::new(value))
}

/// The `DumpDataCollector` a collector service holds.
struct DumpCollector(symfony_http_kernel::profiler::Collector);

impl DumpNonceTarget for DumpCollector {
    fn get_dumps_count(&self) -> i64 {
        let collector = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        collector
            .as_any()
            .downcast_ref::<DumpDataCollector>()
            .map_or(0, DumpDataCollector::get_dumps_count)
    }

    fn set_nonce(&self, script_nonce: Option<&str>, style_nonce: Option<&str>) {
        let mut collector = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(dump) = collector.as_any_mut().downcast_mut::<DumpDataCollector>() {
            dump.set_nonce(script_nonce, style_nonce);
        }
    }
}

/// The `FileLinkFormatter` a value holds (the `debug.file_link_formatter`
/// service).
fn file_link_formatter(value: &Value) -> Option<FileLinkFormatter> {
    value
        .as_object()?
        .downcast_ref::<FileLinkFormatterObject>()
        .map(|object| object.0.clone())
}

/// The `HtmlDumper` service: its constructor's arguments and its
/// `setDisplayOptions()` calls. Each Twig environment (one per thread)
/// gets its own dumper made from them.
#[derive(Default)]
pub struct DumperSettings {
    charset: Option<String>,
    flags: i64,
    display_options: Vec<PhpArray>,
    file_link_formatter: Option<FileLinkFormatter>,
}

impl DumperSettings {
    /// A new dumper with these settings.
    pub fn build(&self) -> HtmlDumper {
        let mut dumper = HtmlDumper::new(None, self.charset.as_deref(), self.flags);
        for options in &self.display_options {
            dumper.set_display_options(options);
        }
        if let Some(formatter) = &self.file_link_formatter {
            let formatter = Mutex::new(formatter.clone());
            let format: symfony_var_dumper::dumper::html_dumper::FileLinkFormatter =
                Arc::new(move |file: &[u8], line: i64| {
                    formatter
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .format(file, line)
                        .map(|link| link.as_bytes().to_vec())
                });
            dumper.set_file_link_formatter(Some(format));
        }
        dumper
    }

    /// `setDisplayOptions($options)`.
    fn set_display_options(&mut self, options: &PhpArray) {
        let mut rest = options.clone();
        if let Some(format) = rest.remove(&Key::from("fileLinkFormat")) {
            self.file_link_formatter = file_link_formatter(&format);
            if self.file_link_formatter.is_none() {
                let mut format_option = PhpArray::new();
                format_option.insert("fileLinkFormat", format);
                self.display_options.push(format_option);
            }
        }
        self.display_options.push(rest);
    }
}

/// `new HtmlDumper($output, $charset, $flags)`, with `setDisplayOptions()`.
fn construct_html_dumper(arguments: &PhpArray) -> Value {
    let charset = argument(arguments, 1, "charset");
    let settings = DumperSettings {
        charset: (!charset.is_null()).then(|| string(&charset)),
        flags: php2rs_compatibility_tools::value::ops::to_int(&argument(arguments, 2, "flags")),
        ..DumperSettings::default()
    };
    ServiceObject::with_methods(
        HTML_DUMPER,
        Arc::new(Mutex::new(settings)),
        &["setDisplayOptions"],
        |settings, _, arguments| {
            if let Some(Value::Array(options)) = arguments.first() {
                settings
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .set_display_options(options);
            }
            Some(Ok(Value::Null))
        },
    )
}

/// `FileLinkFormatter::generateUrlFormat($router, $routeName,
/// $queryString)`: the route's URL and the query string, or null when the
/// route cannot be generated.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls factories as fallible"
)]
fn generate_url_format(arguments: &PhpArray) -> Result<Value> {
    let router = argument(arguments, 0, "router");
    let route = string(&argument(arguments, 1, "routeName"));
    let query = string(&argument(arguments, 2, "queryString"));
    let url = router.as_object().and_then(|router| {
        router
            .call_method("generate", &[Value::from(route.as_str())])
            .and_then(std::result::Result::ok)
    });
    Ok(url.map_or(Value::Null, |url| {
        let mut url = url.to_php_string().unwrap_or_default().as_bytes().to_vec();
        url.extend_from_slice(query.as_bytes());
        Value::String(PhpString::from(url))
    }))
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the bundle's services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per service of the bundle"
)]
pub fn register_classes(registry: &mut ClassRegistry) {
    // the extension's `Configuration`, which `getConfiguration()` reflects
    if registry.class(CONFIGURATION_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(CONFIGURATION_INTERFACE));
    }
    registry.add_class(
        ClassMetadata::class(crate::dependency_injection::Configuration::CLASS)
            .with_interfaces(&[CONFIGURATION_INTERFACE]),
    );

    add(registry, PROFILER_CONTROLLER, |arguments| {
        let class = PROFILER_CONTROLLER;
        let base_dir = argument(arguments, 5, "baseDir");
        let templates = match argument(arguments, 3, "templates") {
            Value::Array(templates) => templates,
            _ => PhpArray::new(),
        };
        let controller = ProfilerController::new(
            url_generator(argument(arguments, 0, "generator")),
            profiler(class, arguments, 1)?,
            twig(class, arguments, 2)?,
            templates,
            csp_handler(class, arguments, 4)?,
            (!base_dir.is_null()).then(|| string(&base_dir)),
        );
        Ok(ServiceObject::value(class, Arc::new(controller)))
    });

    add(registry, ROUTER_CONTROLLER, |arguments| {
        let class = ROUTER_CONTROLLER;
        let matcher = argument(arguments, 2, "matcher");
        let routes = match argument(arguments, 3, "routes") {
            Value::Null => None,
            given => Some(RouteCollectionObject::of(&given).ok_or_else(|| {
                type_error(
                    class,
                    3,
                    "routes",
                    "?Symfony\\Component\\Routing\\RouteCollection",
                    &given,
                )
            })?),
        };
        let providers = argument(arguments, 4, "expressionLanguageProviders");
        let controller = RouterController::new(
            profiler(class, arguments, 0)?,
            twig(class, arguments, 1)?,
            (!matcher.is_null()).then_some(matcher),
            routes,
            Vec::new(),
        )
        .with_lazy_providers(Arc::new(move || {
            let values: Vec<Value> = match &providers {
                Value::Array(values) => values.values().cloned().collect(),
                other => match symfony_dependency_injection::object::downcast::<
                    symfony_dependency_injection::argument::RewindableGenerator,
                >(other)
                {
                    Some(generator) => generator
                        .get_iterator()
                        .map(|pair| pair.map(|(_, value)| value))
                        .collect::<std::result::Result<_, _>>()
                        .map_err(|e| Arc::new(e) as symfony_http_kernel::exception::Throwable)?,
                    None => Vec::new(),
                },
            };
            Ok(values
                .iter()
                .filter_map(ExpressionLanguageProviderObject::of)
                .collect())
        }));
        Ok(ServiceObject::value(class, Arc::new(controller)))
    });

    add(registry, EXCEPTION_PANEL_CONTROLLER, |arguments| {
        let class = EXCEPTION_PANEL_CONTROLLER;
        let given = argument(arguments, 0, "errorRenderer");
        let renderer = ErrorRendererObject::html_of(&given).ok_or_else(|| {
            type_error(
                class,
                0,
                "errorRenderer",
                symfony_http_kernel::services::HTML_ERROR_RENDERER,
                &given,
            )
        })?;
        let controller = ExceptionPanelController::new(renderer, profiler(class, arguments, 1)?);
        Ok(ServiceObject::value(class, Arc::new(controller)))
    });

    add(registry, NONCE_GENERATOR, |_| {
        Ok(ServiceObject::value(
            NONCE_GENERATOR,
            Arc::new(NonceGenerator),
        ))
    });

    add(registry, CSP_HANDLER, |arguments| {
        let given = argument(arguments, 0, "nonceGenerator");
        let generator = ServiceObject::<NonceGenerator>::of(&given)
            .ok_or_else(|| type_error(CSP_HANDLER, 0, "nonceGenerator", NONCE_GENERATOR, &given))?;
        let handler =
            ContentSecurityPolicyHandler::new(generator as Arc<dyn NonceGeneratorInterface>);
        Ok(ServiceObject::with_methods(
            CSP_HANDLER,
            Arc::new(handler),
            &["reset"],
            |handler, _, _| {
                handler.reset();
                Some(Ok(Value::Null))
            },
        ))
    });

    add(registry, HTML_DUMPER, |arguments| {
        Ok(construct_html_dumper(arguments))
    });

    add(registry, WEB_PROFILER_EXTENSION, |arguments| {
        let dumper = match argument(arguments, 0, "dumper") {
            Value::Null => None,
            given => Some(
                ServiceObject::<Mutex<DumperSettings>>::of(&given).ok_or_else(|| {
                    type_error(
                        WEB_PROFILER_EXTENSION,
                        0,
                        "dumper",
                        &format!("?{HTML_DUMPER}"),
                        &given,
                    )
                })?,
            ),
        };
        // Each thread's environment has its own extension: a reset of the
        // service reaches all of them.
        let resets = ResetSignal::default();
        let signal = resets.clone();
        let make = move || {
            let dumper = dumper
                .as_ref()
                .map(|d| d.lock().unwrap_or_else(PoisonError::into_inner).build());
            let extension = WebProfilerExtension::new(dumper).with_reset_signal(signal.clone());
            let extension: Rc<dyn Extension> = Rc::new(extension);
            Ok(extension)
        };
        Ok(ExtensionObject::new(WEB_PROFILER_EXTENSION, make)
            .with_reset(move || resets.reset())
            .with_configuration(declare_constants)
            .into_value())
    });

    add(registry, CODE_EXTENSION, |arguments| {
        let format = argument(arguments, 0, "fileLinkFormat");
        let formatter = file_link_formatter(&format);
        let format = match &format {
            Value::Null | Value::Bool(false) => None,
            _ if formatter.is_some() => None,
            other => Some(other.to_php_string().unwrap_or_default()),
        };
        let project_dir = string(&argument(arguments, 1, "projectDir"));
        let charset = string(&argument(arguments, 2, "charset"));
        Ok(ExtensionObject::value(CODE_EXTENSION, move || {
            let format = match (&formatter, &format) {
                (Some(formatter), _) => FileLinkFormat::Formatter(Mutex::new(formatter.clone())),
                (None, Some(format)) => FileLinkFormat::Format(format.clone()),
                (None, None) => FileLinkFormat::None,
            };
            let extension: Rc<dyn Extension> =
                Rc::new(CodeExtension::new(format, project_dir.as_bytes(), &charset));
            Ok(extension)
        }))
    });

    let mut formatter = registry.class(FILE_LINK_FORMATTER).map_or_else(
        || ClassMetadata::class(FILE_LINK_FORMATTER),
        |c| (*c).clone(),
    );
    if !formatter
        .methods
        .iter()
        .any(|m| m.name.eq_ignore_ascii_case("generateUrlFormat"))
    {
        formatter.methods.push(
            MethodMetadata::public("generateUrlFormat")
                .with_static(true)
                .with_return_type("?string")
                .with_implementation(generate_url_format),
        );
        registry.add_class(formatter);
    }

    let listener = registry
        .class(TOOLBAR_LISTENER)
        .map_or_else(|| ClassMetadata::class(TOOLBAR_LISTENER), |c| (*c).clone())
        .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
        .with_method(subscribed_events_method());
    registry.add_class(listener);
    add(registry, TOOLBAR_LISTENER, construct_toolbar_listener);

    symfony_event_dispatcher::dependency_injection::declare_subscriber(
        registry,
        LINK_LOG_LISTENER,
        ProfilerLinkLogListener::get_subscribed_events(),
    );
    add(registry, LINK_LOG_LISTENER, |arguments| {
        let logger = argument(arguments, 0, "logger");
        let router = argument(arguments, 1, "urlGenerator");
        let listener = ProfilerLinkLogListener::new(
            logger_of(&logger),
            (!router.is_null()).then(|| url_generator(router)),
        );
        Ok(CallableObject::subscriber(Arc::new(listener) as _).into_value())
    });
}

/// `public static function getSubscribedEvents(): array` as method
/// metadata, for `RegisterListenersPass`.
fn subscribed_events_method() -> MethodMetadata {
    let events = WebDebugToolbarListener::get_subscribed_events()
        .into_iter()
        .map(|(event, subscription)| (Key::from(event), subscription_value(&subscription)))
        .collect::<PhpArray>();
    MethodMetadata::public("getSubscribedEvents")
        .with_static(true)
        .with_return_type("array")
        .with_returns(Value::Array(events))
}

/// The lazy proxy of the `twig` service.
struct LazyTwig(Value);

impl LazyTwig {
    fn environment(&self) -> std::result::Result<Arc<EnvironmentObject>, ::twig::Error> {
        let twig = service_object::initialize_lazy_object(&self.0)
            .map_err(|e| ::twig::Error::exception(e.class(), e.message().as_bytes().to_vec()))?;
        EnvironmentObject::of(&twig).ok_or_else(|| {
            ::twig::Error::logic(format!(
                "The \"{}\" service is not a Twig environment.",
                twig.debug_type()
            ))
        })
    }
}

impl TemplateRenderer for LazyTwig {
    fn render(&self, name: &str, context: PhpArray) -> std::result::Result<Vec<u8>, ::twig::Error> {
        TemplateRenderer::render(&*self.environment()?, name, context)
    }

    fn render_block(
        &self,
        name: &str,
        block: &str,
        context: PhpArray,
    ) -> std::result::Result<Vec<u8>, ::twig::Error> {
        TemplateRenderer::render_block(&*self.environment()?, name, block, context)
    }
}

/// `new WebDebugToolbarListener($twig, $interceptRedirects, $mode,
/// $urlGenerator, $excludedAjaxPaths, $cspHandler, $dumpDataCollector,
/// $ajaxReplace)`.
fn construct_toolbar_listener(arguments: &PhpArray) -> Result<Value> {
    let class = TOOLBAR_LISTENER;
    let twig_value = argument(arguments, 0, "twig");
    // a lazy proxy of the service: the environment is made for the first toolbar
    let twig: Arc<dyn TemplateRenderer> = if service_object::is_lazy_object(&twig_value) {
        Arc::new(LazyTwig(twig_value))
    } else {
        EnvironmentObject::of(&twig_value)
            .ok_or_else(|| type_error(class, 0, "twig", "Twig\\Environment", &twig_value))?
    };
    let defaults = Options::default();
    let mode = argument(arguments, 2, "mode");
    let router = argument(arguments, 3, "urlGenerator");
    let paths = argument(arguments, 4, "excludedAjaxPaths");
    let options = Options {
        intercept_redirects: argument(arguments, 1, "interceptRedirects").is_truthy(),
        mode: if mode.is_null() {
            defaults.mode
        } else {
            php2rs_compatibility_tools::value::ops::to_int(&mode)
        },
        url_generator: (!router.is_null()).then(|| url_generator(router)),
        excluded_ajax_paths: if paths.is_null() {
            defaults.excluded_ajax_paths
        } else {
            string(&paths)
        },
        csp_handler: csp_handler(class, arguments, 5)?,
        dump_data_collector: collector_of(&argument(arguments, 6, "dumpDataCollector"))
            .map(|collector| Arc::new(DumpCollector(collector)) as Arc<dyn DumpNonceTarget>),
        ajax_replace: argument(arguments, 7, "ajaxReplace").is_truthy(),
    };
    let listener = Arc::new(WebDebugToolbarListener::new(twig, options));
    Ok(CallableObject::subscriber(Arc::clone(&listener) as _)
        .with_methods(&["isEnabled"], move |_, _| {
            Some(Ok(Value::Bool(listener.is_enabled())))
        })
        .into_value())
}
