//! The constructors of the run-time services `TwigBundle` defines
//! (`Resources/config/twig.php`) that the Twig bridge gives:
//! `twig.app_variable` (`AppVariable`), `twig.profile`,
//! `twig.mime_body_renderer` (`BodyRenderer`),
//! `twig.extension.profiler`, `twig.extension.trans`,
//! `twig.extension.routing`, `twig.extension.httpkernel` with
//! `twig.runtime.httpkernel` (`HttpKernelRuntime`),
//! `twig.extension.httpfoundation`, `twig.extension.htmlsanitizer`, `twig.extension.importmap` (the
//! `twig.runtime.importmap` runtime waits for a run-time
//! `asset_mapper.importmap.renderer` service), the listener of the
//! `#[Template]` attribute, and the form services
//! ([`crate::form_services`]). Each extension service is an
//! [`ExtensionObject`] that makes the extension for each thread's
//! environment.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions (Rc); services are shared (Arc)"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_asset::service_object::{PACKAGES, PackagesObject};
use symfony_asset_mapper::import_map::ImportMapRenderer;
use symfony_asset_mapper::service_object::{IMPORT_MAP_RENDERER, ServiceObject};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, to_thrown};
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_error_handler::error_renderer::html_error_renderer::Debug;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::url_helper_object::{self, UrlHelperObject};
use symfony_http_kernel::debug::services::StopwatchObject;
use symfony_http_kernel::fragment::{FragmentHandlerObject, FragmentUriGeneratorObject};
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::services::{
    LATE_COLLECTOR, collector_value, register_collector_class,
};
use symfony_http_kernel::services::{
    ErrorRendererObject, URI_SIGNER, UriSignerObject, add_static, arc_of, renderer_debug,
    renderer_debug_value,
};
use symfony_mime::dependency_injection::mailer_objects::{
    BodyRendererObject, HTML_TO_TEXT_CONVERTER_INTERFACE, converter_of,
};
pub use symfony_routing::service_url_generator::ServiceUrlGenerator;
use symfony_translation::dependency_injection::extractor_services::ExtractorObject;
use symfony_translation::locale_switcher::LocaleSwitcherObject;
use symfony_twig_bridge::AppVariable;
use symfony_twig_bridge::data_collector::TwigDataCollector;
use symfony_twig_bridge::error_renderer::{TwigErrorRenderer, twig_error_renderer};
use symfony_twig_bridge::event_listener::{TemplateAttributeListener, template_attribute_listener};
use symfony_twig_bridge::extension::http_kernel_extension::HttpKernelRuntime;
use symfony_twig_bridge::extension::{
    AssetExtension, CsrfExtension, CsrfRuntime, EmojiExtension, ExpressionExtension,
    HtmlSanitizerExtension, HttpFoundationExtension, HttpKernelExtension, ImportMapExtension,
    ImportMapRuntime, ProfilerExtension, RoutingExtension, SerializerExtension, SerializerRuntime,
    StopwatchExtension, TranslationExtension, WebLinkExtension, WorkflowExtension, YamlExtension,
};
use symfony_twig_bridge::mime::BodyRenderer;
use symfony_twig_bridge::service::{
    ENVIRONMENT, EnvironmentObject, ExtensionObject, RuntimeObject,
};
use symfony_twig_bridge::translation::TwigExtractor;
use symfony_workflow::dependency_injection::workflow_services::registry_of;
use twig::extension::Extension;
use twig::profiler::profile::Profile;

use crate::services::{add, argument, translator};

/// `BodyRenderer::class`.
const BODY_RENDERER: &str = "Symfony\\Bridge\\Twig\\Mime\\BodyRenderer";

/// `TwigExtractor::class`.
const TWIG_EXTRACTOR: &str = "Symfony\\Bridge\\Twig\\Translation\\TwigExtractor";

/// `Twig\Profiler\Profile`.
pub const PROFILE: &str = "Twig\\Profiler\\Profile";

/// The `twig.profile` service. A Twig profile is bound to the thread of its
/// environment, so the service holds none itself: each thread has a
/// profile of the service ([`ProfileObject::profile`]), which the
/// thread's `ProfilerExtension` profiles into and the `twig` data
/// collector reads.
#[derive(Debug)]
pub struct ProfileObject {
    id: u64,
}

impl Default for ProfileObject {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }
}

thread_local! {
    /// The profiles of the `twig.profile` services, on this thread.
    static PROFILES: RefCell<HashMap<u64, Rc<Profile>>> = RefCell::new(HashMap::new());
}

impl ProfileObject {
    /// The service's profile on this thread.
    pub fn profile(&self) -> Rc<Profile> {
        PROFILES.with(|profiles| {
            Rc::clone(
                profiles
                    .borrow_mut()
                    .entry(self.id)
                    .or_insert_with(|| Rc::new(Profile::default())),
            )
        })
    }
}

impl PhpObject for ProfileObject {
    fn class(&self) -> &str {
        PROFILE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// A constructor argument of the wrong type, as PHP's `TypeError`.
fn type_error(class: &str, position: i64, name: &str, ty: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The key of the next service in [`PROFILER_EXTENSIONS`].
static NEXT_PROFILER_EXTENSION: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The extensions that the environments of this thread made from each
    /// `twig.extension.profiler` service.
    static PROFILER_EXTENSIONS: RefCell<HashMap<u64, Vec<Weak<ProfilerExtension>>>> =
        RefCell::new(HashMap::new());
}

/// `new ProfilerExtension($profile, $stopwatch)`. `reset()` resets the
/// extensions of the thread that calls it.
fn construct_profiler_extension(arguments: &PhpArray) -> Result<Value, Error> {
    let profile = argument(arguments, 0, "profile")
        .cloned()
        .unwrap_or_default();
    let Some(profile) = arc_of::<ProfileObject>(&profile) else {
        return Err(type_error(
            ProfilerExtension::CLASS,
            0,
            "profile",
            PROFILE,
            &profile,
        ));
    };
    // ?Stopwatch $stopwatch = null: the `debug.stopwatch` service.
    let stopwatch = match argument(arguments, 1, "stopwatch") {
        None => None,
        Some(value) if value.is_null() => None,
        Some(value) => Some(StopwatchObject::of(value).ok_or_else(|| {
            type_error(
                ProfilerExtension::CLASS,
                1,
                "stopwatch",
                "?Symfony\\Component\\Stopwatch\\Stopwatch",
                value,
            )
        })?),
    };
    let id = NEXT_PROFILER_EXTENSION.fetch_add(1, Ordering::Relaxed);
    let service = ExtensionObject::new(ProfilerExtension::CLASS, move || {
        let extension = Rc::new(ProfilerExtension::new(profile.profile(), stopwatch.clone()));
        PROFILER_EXTENSIONS.with_borrow_mut(|extensions| {
            let extensions = extensions.entry(id).or_default();
            extensions.retain(|extension| extension.strong_count() > 0);
            extensions.push(Rc::downgrade(&extension));
        });
        Ok(extension as Rc<dyn Extension>)
    })
    .with_reset(move || {
        let extensions: Vec<Rc<ProfilerExtension>> = PROFILER_EXTENSIONS.with_borrow(|all| {
            let extensions = all.get(&id).into_iter().flatten();
            extensions.filter_map(Weak::upgrade).collect()
        });
        for extension in extensions {
            extension.reset();
        }
    });
    Ok(service.into_value())
}

/// Declares to `registry` the constructors of the bridge's run-time Twig
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_error_renderer(registry);
    register_template_listener(registry);
    register_html_sanitizer(registry);
    register_emoji(registry);
    register_workflow(registry);
    register_extractor(registry);
    #[cfg(feature = "validator")]
    register_validator(registry);
    add(registry, PROFILE, |_| {
        Ok(Value::Object(Arc::new(ProfileObject::default())))
    });
    register_data_collector(registry);
    add(
        registry,
        ProfilerExtension::CLASS,
        construct_profiler_extension,
    );
    add(registry, TranslationExtension::CLASS, |arguments| {
        let translator = translator(arguments, TranslationExtension::CLASS)?;
        Ok(ExtensionObject::value(
            TranslationExtension::CLASS,
            move || {
                let extension: Rc<dyn Extension> =
                    Rc::new(TranslationExtension::new(translator.clone()));
                Ok(extension)
            },
        ))
    });
    add(registry, RoutingExtension::CLASS, |arguments| {
        let generator = argument(arguments, 0, "generator")
            .cloned()
            .unwrap_or_default();
        if !matches!(generator, Value::Object(_)) {
            return Err(type_error(
                RoutingExtension::CLASS,
                0,
                "generator",
                "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
                &generator,
            ));
        }
        Ok(ExtensionObject::value(RoutingExtension::CLASS, move || {
            let generator = ServiceUrlGenerator::new(generator.clone());
            let extension: Rc<dyn Extension> = Rc::new(RoutingExtension::new(Box::new(generator)));
            Ok(extension)
        }))
    });
    register_asset_and_expression(registry);
    add(registry, HttpKernelExtension::CLASS, |_| {
        Ok(ExtensionObject::value(HttpKernelExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(HttpKernelExtension);
            Ok(extension)
        }))
    });
    register_http_kernel_runtime(registry);
    register_import_map(registry);
    register_serializer(registry);
    register_csrf(registry);
    add(registry, YamlExtension::CLASS, |_| {
        Ok(ExtensionObject::value(YamlExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(YamlExtension);
            Ok(extension)
        }))
    });
    register_web_link_and_stopwatch(registry);
    register_body_renderer(registry);
    register_http_foundation(registry);
    add(registry, AppVariable::CLASS, |_| {
        Ok(Value::Object(Arc::new(AppVariable::new())))
    });
    crate::form_services::register_classes(registry);
}

/// The `TypeError` of a `$uriSigner` that is no signer.
fn signer_error(given: &Value) -> Error {
    type_error(
        HttpFoundationExtension::CLASS,
        1,
        "uriSigner",
        &format!("?{URI_SIGNER}"),
        given,
    )
}

/// `twig.extension.httpfoundation` (`new HttpFoundationExtension($urlHelper,
/// $uriSigner)`).
fn register_http_foundation(registry: &mut ClassRegistry) {
    add(registry, HttpFoundationExtension::CLASS, |arguments| {
        let given = argument(arguments, 0, "urlHelper")
            .cloned()
            .unwrap_or_default();
        let Some(helper) = UrlHelperObject::helper(&given) else {
            return Err(type_error(
                HttpFoundationExtension::CLASS,
                0,
                "urlHelper",
                url_helper_object::CLASS,
                &given,
            ));
        };
        // `uri_signer` is a lazy service
        let uri_signer = argument(arguments, 1, "uriSigner")
            .filter(|given| !given.is_null())
            .cloned();
        if let Some(given) = &uri_signer
            && given.as_object().is_none_or(|object| {
                object.class() != URI_SIGNER && !object.instance_of(URI_SIGNER)
            })
        {
            return Err(signer_error(given));
        }
        Ok(ExtensionObject::value(
            HttpFoundationExtension::CLASS,
            move || {
                let mut extension = HttpFoundationExtension::new(helper.clone());
                if let Some(signer) = uri_signer.clone() {
                    extension = extension.with_lazy_uri_signer(move || {
                        initialize_lazy_object(&signer)
                            .map_err(to_thrown)
                            .and_then(|signer| {
                                UriSignerObject::of(&signer)
                                    .ok_or_else(|| to_thrown(signer_error(&signer)))
                            })
                            .map_err(|e| {
                                twig::Error::exception(e.class, e.message.as_bytes().to_vec())
                            })
                    });
                }
                let extension: Rc<dyn Extension> = Rc::new(extension);
                Ok(extension)
            },
        ))
    });
}

/// The `twig.runtime.httpkernel` service (`new
/// HttpKernelRuntime($handler, $fragmentUriGenerator)`).
fn register_http_kernel_runtime(registry: &mut ClassRegistry) {
    add(registry, HttpKernelRuntime::CLASS, |arguments| {
        let given = argument(arguments, 0, "handler")
            .cloned()
            .unwrap_or_default();
        let given = initialize_lazy_object(&given)?;
        let handler = FragmentHandlerObject::of(&given).ok_or_else(|| {
            type_error(
                HttpKernelRuntime::CLASS,
                0,
                "handler",
                "Symfony\\Component\\HttpKernel\\Fragment\\FragmentHandler",
                &given,
            )
        })?;
        let generator = argument(arguments, 1, "fragmentUriGenerator")
            .cloned()
            .unwrap_or_default();
        let generator = if generator.is_null() {
            None
        } else {
            Some(FragmentUriGeneratorObject::of(&generator).ok_or_else(|| {
                type_error(
                    HttpKernelRuntime::CLASS,
                    1,
                    "fragmentUriGenerator",
                    "?Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGeneratorInterface",
                    &generator,
                )
            })?)
        };
        Ok(RuntimeObject::value(HttpKernelRuntime::CLASS, move || {
            let runtime: twig::runtime_loader::Runtime = Rc::new(HttpKernelRuntime::new(
                Arc::clone(&handler),
                generator.clone(),
            ));
            Ok(runtime)
        }))
    });
}

/// `CsrfExtension` and the `twig.runtime.security_csrf` service
/// (`new CsrfRuntime($csrfTokenManager)`).
fn register_csrf(registry: &mut ClassRegistry) {
    add(registry, CsrfExtension::CLASS, |_| {
        Ok(ExtensionObject::value(CsrfExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(CsrfExtension);
            Ok(extension)
        }))
    });
    add(registry, CsrfRuntime::CLASS, |arguments| {
        let given = argument(arguments, 0, "csrfTokenManager")
            .cloned()
            .unwrap_or_default();
        let manager = symfony_security_csrf::values::token_manager_of(&given).ok_or_else(|| {
            type_error(
                CsrfRuntime::CLASS,
                0,
                "csrfTokenManager",
                "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
                &given,
            )
        })?;
        Ok(RuntimeObject::value(CsrfRuntime::CLASS, move || {
            let runtime: twig::runtime_loader::Runtime =
                Rc::new(CsrfRuntime::new(Arc::clone(&manager)));
            Ok(runtime)
        }))
    });
}

/// `ImportMapExtension` and the `twig.runtime.importmap` service
/// (`new ImportMapRuntime($importMapRenderer)`).
fn register_import_map(registry: &mut ClassRegistry) {
    add(registry, ImportMapExtension::CLASS, |_| {
        Ok(ExtensionObject::value(ImportMapExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(ImportMapExtension);
            Ok(extension)
        }))
    });
    add(registry, ImportMapRuntime::CLASS, |arguments| {
        let given = argument(arguments, 0, "importMapRenderer")
            .cloned()
            .unwrap_or_default();
        let renderer = ServiceObject::<ImportMapRenderer>::of(&given).ok_or_else(|| {
            type_error(
                ImportMapRuntime::CLASS,
                0,
                "importMapRenderer",
                IMPORT_MAP_RENDERER,
                &given,
            )
        })?;
        Ok(RuntimeObject::value(ImportMapRuntime::CLASS, move || {
            let runtime: twig::runtime_loader::Runtime =
                Rc::new(ImportMapRuntime::new(Box::new(Arc::clone(&renderer))));
            Ok(runtime)
        }))
    });
}

/// `SerializerExtension` and the `twig.runtime.serialize` service
/// (`new SerializerRuntime($serializer)`).
fn register_serializer(registry: &mut ClassRegistry) {
    add(registry, SerializerExtension::CLASS, |_| {
        Ok(ExtensionObject::value(SerializerExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(SerializerExtension);
            Ok(extension)
        }))
    });
    add(registry, SerializerRuntime::CLASS, |arguments| {
        let given = argument(arguments, 0, "serializer")
            .cloned()
            .unwrap_or_default();
        let serializer = symfony_serializer::dependency_injection::component_of(&given)
            .filter(|c| c.as_serializer().is_some() || c.as_normalizer().is_some())
            .ok_or_else(|| {
                type_error(
                    SerializerRuntime::CLASS,
                    0,
                    "serializer",
                    "Symfony\\Component\\Serializer\\SerializerInterface|Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface",
                    &given,
                )
            })?;
        Ok(RuntimeObject::value(SerializerRuntime::CLASS, move || {
            let runtime: twig::runtime_loader::Runtime =
                Rc::new(SerializerRuntime::new(serializer.clone()).ok_or_else(|| {
                    twig::Error::logic("The serializer is neither a SerializerInterface nor a NormalizerInterface.")
                })?);
            Ok(runtime)
        }))
    });
}

/// `twig.extension.htmlsanitizer`: `new HtmlSanitizerExtension($sanitizers,
/// $defaultSanitizer)`, the sanitizers a service locator.
fn register_html_sanitizer(registry: &mut ClassRegistry) {
    let class = HtmlSanitizerExtension::CLASS;
    add(registry, class, move |arguments| {
        let given = argument(arguments, 0, "sanitizers")
            .cloned()
            .unwrap_or_default();
        let sanitizers = symfony_form::dependency_injection::services::sanitizers_of(&given)
            .ok_or_else(|| {
                type_error(
                    class,
                    0,
                    "sanitizers",
                    "Psr\\Container\\ContainerInterface",
                    &given,
                )
            })?;
        let default = argument(arguments, 1, "defaultSanitizer")
            .and_then(Value::to_php_string)
            .map(|name| name.to_string_lossy().into_owned());
        Ok(ExtensionObject::value(class, move || {
            let extension: Rc<dyn Extension> = Rc::new(HtmlSanitizerExtension::new(
                Arc::clone(&sanitizers),
                default.as_deref(),
            ));
            Ok(extension)
        }))
    });
}

/// `new EmojiExtension()`: the `twig.extension.emoji` service. Its
/// `container.remove_if_missing` tags look for the classes that the
/// transliterator needs, which are there with the feature `emoji`.
fn register_emoji(registry: &mut ClassRegistry) {
    if cfg!(feature = "emoji") {
        for class in [
            "Transliterator",
            "Symfony\\Component\\Emoji\\EmojiTransliterator",
        ] {
            if registry.class(class).is_none() {
                registry.add_class(ClassMetadata::class(class));
            }
        }
    }
    add(registry, EmojiExtension::CLASS, |arguments| {
        let catalog = argument(arguments, 0, "defaultCatalog")
            .and_then(Value::as_string)
            .map(|catalog| catalog.to_string_lossy().into_owned());
        Ok(ExtensionObject::value(EmojiExtension::CLASS, move || {
            let extension: Rc<dyn Extension> = Rc::new(EmojiExtension::new(catalog.as_deref())?);
            Ok(extension)
        }))
    });
}

/// `new WorkflowExtension($workflowRegistry)`: the
/// `workflow.twig_extension` service.
fn register_workflow(registry: &mut ClassRegistry) {
    add(registry, WorkflowExtension::CLASS, |arguments| {
        let given = argument(arguments, 0, "workflowRegistry")
            .cloned()
            .unwrap_or_default();
        let workflows = registry_of(&given).ok_or_else(|| {
            type_error(
                WorkflowExtension::CLASS,
                0,
                "workflowRegistry",
                "Symfony\\Component\\Workflow\\Registry",
                &given,
            )
        })?;
        Ok(ExtensionObject::value(
            WorkflowExtension::CLASS,
            move || {
                let extension: Rc<dyn Extension> =
                    Rc::new(WorkflowExtension::new(Arc::clone(&workflows)));
                Ok(extension)
            },
        ))
    });
}

/// `new TwigExtractor($twig)`: the `twig.translation.extractor` service.
fn register_extractor(registry: &mut ClassRegistry) {
    add(registry, TWIG_EXTRACTOR, |arguments| {
        let twig = environment(arguments, TWIG_EXTRACTOR)?;
        Ok(ExtractorObject::value(
            TWIG_EXTRACTOR,
            Arc::new(TwigExtractor::new(twig)),
        ))
    });
}

/// `new TwigValidator($twig)`: the `twig.validator` service.
#[cfg(feature = "validator")]
fn register_validator(registry: &mut ClassRegistry) {
    use symfony_twig_bridge::validator::constraints::twig::Twig;
    use symfony_twig_bridge::validator::constraints::twig_validator::TwigValidator;
    use symfony_validator::dependency_injection::ConstraintValidatorObject;

    Twig::register();
    add(registry, TwigValidator::CLASS, |arguments| {
        let twig = environment(arguments, TwigValidator::CLASS)?;
        Ok(ConstraintValidatorObject::value(
            TwigValidator::CLASS,
            Arc::new(TwigValidator::new(twig)),
        ))
    });
}

/// The `Environment $twig` argument, the first of `class`.
fn environment(
    arguments: &PhpArray,
    class: &str,
) -> symfony_dependency_injection::exception::Result<Arc<EnvironmentObject>> {
    let given = argument(arguments, 0, "twig").cloned().unwrap_or_default();
    EnvironmentObject::of(&given)
        .ok_or_else(|| type_error(class, 0, "twig", "Twig\\Environment", &given))
}

/// `new TemplateAttributeListener($twig)`.
fn register_template_listener(registry: &mut ClassRegistry) {
    let class = template_attribute_listener::CLASS;
    add(registry, class, move |arguments| {
        let twig = environment(arguments, class)?;
        let listener = Arc::new(TemplateAttributeListener::new(twig));
        Ok(CallableObject::subscriber(listener).into_value())
    });
}

/// `new TwigErrorRenderer($twig, $fallbackErrorRenderer, $debug)` and
/// the static `TwigErrorRenderer::isDebug($requestStack, $debug)`.
fn register_error_renderer(registry: &mut ClassRegistry) {
    add(registry, twig_error_renderer::CLASS, |arguments| {
        let given = argument(arguments, 0, "twig").cloned().unwrap_or_default();
        let Some(twig) = EnvironmentObject::of(&given) else {
            return Err(type_error(
                twig_error_renderer::CLASS,
                0,
                "twig",
                "Twig\\Environment",
                &given,
            ));
        };
        let fallback = match argument(arguments, 1, "fallbackErrorRenderer") {
            None | Some(Value::Null) => None,
            Some(given) => Some(ErrorRendererObject::of(given).ok_or_else(|| {
                type_error(
                    twig_error_renderer::CLASS,
                    1,
                    "fallbackErrorRenderer",
                    "?Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer",
                    given,
                )
            })?),
        };
        let debug = match argument(arguments, 2, "debug") {
            None => Debug::Bool(false),
            Some(value @ Value::Object(_)) => renderer_debug(value).ok_or_else(|| {
                type_error(
                    twig_error_renderer::CLASS,
                    2,
                    "debug",
                    "callable|bool",
                    value,
                )
            })?,
            Some(value) => Debug::Bool(value.is_truthy()),
        };
        Ok(ErrorRendererObject::value(
            twig_error_renderer::CLASS,
            Arc::new(TwigErrorRenderer::new(twig, fallback, debug)),
        ))
    });
    add_static(
        registry,
        twig_error_renderer::CLASS,
        "isDebug",
        |arguments| {
            let stack = argument(arguments, 0, "requestStack")
                .and_then(RequestStackObject::stack)
                .unwrap_or_default();
            let debug = argument(arguments, 1, "debug").is_some_and(Value::is_truthy);
            Ok(renderer_debug_value(TwigErrorRenderer::is_debug(
                stack, debug,
            )))
        },
    );
}

/// `data_collector.twig`: `new TwigDataCollector($profile, $twig)`.
fn register_data_collector(registry: &mut ClassRegistry) {
    register_collector_class(
        TwigDataCollector::CLASS,
        Arc::new(|data| Box::new(TwigDataCollector::unserialized(data))),
    );
    // `new TwigDataCollector($profile, $twig)`.
    add(registry, TwigDataCollector::CLASS, |arguments| {
        let given = argument(arguments, 0, "profile")
            .cloned()
            .unwrap_or_default();
        let Some(profile) = arc_of::<ProfileObject>(&given) else {
            return Err(type_error(
                TwigDataCollector::CLASS,
                0,
                "profile",
                PROFILE,
                &given,
            ));
        };
        let twig = argument(arguments, 1, "twig")
            .filter(|twig| !twig.is_null())
            .cloned();
        let collector: Box<dyn ProfiledCollector> = Box::new(TwigDataCollector::new(
            Arc::new(move || profile.profile()),
            twig,
        ));
        Ok(collector_value(
            TwigDataCollector::CLASS,
            Arc::new(Mutex::new(collector)),
            LATE_COLLECTOR,
            Vec::new(),
            None,
        ))
    });
}

/// `twig.extension.assets` and `twig.extension.expression`.
fn register_asset_and_expression(registry: &mut ClassRegistry) {
    add(registry, AssetExtension::CLASS, |arguments| {
        let given = argument(arguments, 0, "packages")
            .cloned()
            .unwrap_or_default();
        let Some(packages) = PackagesObject::of(&given) else {
            return Err(type_error(
                AssetExtension::CLASS,
                0,
                "packages",
                PACKAGES,
                &given,
            ));
        };
        Ok(ExtensionObject::value(AssetExtension::CLASS, move || {
            let extension: Rc<dyn Extension> = Rc::new(AssetExtension::new(Arc::clone(&packages)));
            Ok(extension)
        }))
    });
    add(registry, ExpressionExtension::CLASS, |_| {
        Ok(ExtensionObject::value(ExpressionExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(ExpressionExtension);
            Ok(extension)
        }))
    });
}

/// `WebLinkExtension` and `StopwatchExtension`.
fn register_web_link_and_stopwatch(registry: &mut ClassRegistry) {
    // `new WebLinkExtension(RequestStack $requestStack)`: the
    // `twig.extension.weblink` service.
    add(registry, WebLinkExtension::CLASS, |arguments| {
        let given = argument(arguments, 0, "requestStack")
            .cloned()
            .unwrap_or_default();
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            type_error(
                WebLinkExtension::CLASS,
                0,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?;
        Ok(ExtensionObject::value(WebLinkExtension::CLASS, move || {
            let extension: Rc<dyn Extension> = Rc::new(WebLinkExtension::new(stack.clone()));
            Ok(extension)
        }))
    });
    // `new StopwatchExtension(?Stopwatch $stopwatch = null, bool $enabled
    // = true)`: the `twig.extension.debug.stopwatch` service.
    add(registry, StopwatchExtension::CLASS, |arguments| {
        let stopwatch = argument(arguments, 0, "stopwatch")
            .and_then(symfony_http_kernel::debug::services::StopwatchObject::of);
        let enabled = argument(arguments, 1, "enabled").is_none_or(Value::is_truthy);
        Ok(ExtensionObject::value(
            StopwatchExtension::CLASS,
            move || {
                let extension: Rc<dyn Extension> =
                    Rc::new(StopwatchExtension::new(stopwatch.clone(), enabled));
                Ok(extension)
            },
        ))
    });
}

/// The `twig.mime_body_renderer` service (`new BodyRenderer($twig,
/// $context, $converter, $localeSwitcher)`).
fn register_body_renderer(registry: &mut ClassRegistry) {
    add(registry, BODY_RENDERER, |arguments| {
        let given = |position, name| {
            argument(arguments, position, name)
                .cloned()
                .unwrap_or_default()
        };
        let twig = given(0, "twig");
        let twig = arc_of::<EnvironmentObject>(&twig)
            .ok_or_else(|| type_error(BODY_RENDERER, 0, "twig", ENVIRONMENT, &twig))?;
        let context = given(1, "context").as_array().cloned().unwrap_or_default();
        let converter = given(2, "converter");
        let converter = if converter.is_null() {
            None
        } else {
            Some(converter_of(&converter).ok_or_else(|| {
                type_error(
                    BODY_RENDERER,
                    2,
                    "converter",
                    &format!("?{HTML_TO_TEXT_CONVERTER_INTERFACE}"),
                    &converter,
                )
            })?)
        };
        let locale_switcher = given(3, "localeSwitcher");
        let locale_switcher = if locale_switcher.is_null() {
            None
        } else {
            Some(LocaleSwitcherObject::of(&locale_switcher).ok_or_else(|| {
                type_error(
                    BODY_RENDERER,
                    3,
                    "localeSwitcher",
                    &format!("?{}", symfony_translation::locale_switcher::CLASS),
                    &locale_switcher,
                )
            })?)
        };
        Ok(BodyRendererObject::value(
            BODY_RENDERER,
            Arc::new(BodyRenderer::new(twig, context, converter, locale_switcher)),
        ))
    });
}
