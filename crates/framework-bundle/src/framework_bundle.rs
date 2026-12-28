//! Port of Symfony\Bundle\FrameworkBundle\FrameworkBundle.php: the bundle,
//! which registers the framework's compiler passes and the `framework`
//! extension, and sets the `Request` and `BinaryFileResponse` statics
//! from the container's parameters when it boots.
//!
//! What PHP decides with `class_exists()` in `addCompilerPassIfExists()`
//! is decided by the container's class registry (the autoloader of a
//! converted application): `FormPass` is added when the registry knows its
//! class, whose constructor must give the pass. The passes of components
//! this port links always exist, so they are added directly.
//! symfony-config has no `ClassExistenceResource`, so
//! `addCompilerPassIfExists()` tracks no resource (see
//! symfony-dependency-injection's `ContainerBuilder`). The components'
//! other passes are added by the components' own bundles, which this
//! bundle requires ([`FrameworkBundle::required_bundles`]).
//!
//! `boot()` does not set `$_ENV['DOCTRINE_DEPRECATIONS']` (a bundle cannot
//! reach the kernel's globals, and Rust cannot change the process
//! environment safely while other threads run), and does not configure an
//! `ErrorHandler` (there is no handler for `debug.error_handler_configurator` to configure).
//! `considerProfilerEnabled()` reads `$GLOBALS['app']` and `$_SERVER`,
//! which a build-time port does not have; it is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle FrameworkBundle.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_dependency_injection::compiler::{
    AddBehaviorDescribingTagsPass, Pass, PassType, RegisterReverseContainerPass,
};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::undefined_extension_handler::UndefinedExtensionHandler;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};
use symfony_event_dispatcher::dependency_injection::AddEventAliasesPass;
use symfony_http_foundation::binary_file_response;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::dependency_injection::{
    ControllerArgumentValueResolverPass, ControllerAttributesListenerPass, FragmentRendererPass,
    LoggerPass, RegisterCompiledExpressionLanguagesPass, RegisterControllerArgumentLocatorsPass,
    RegisterLocaleAwareServicesPass, RemoveEmptyControllerArgumentLocatorsPass,
};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_routing::dependency_injection::{
    AddExpressionLanguageProvidersPass, RoutingControllerPass, RoutingResolverPass,
};

use crate::dependency_injection::compiler::{
    AddDebugLogProcessorPass, ContainerBuilderDebugDumpPass, DefaultCachePoolsPass,
    DefaultMessageBusPass, ErrorLoggerCompilerPass, FindCommandBundlesPass, ProfilerPass,
    RemoveSecretsLoaderWithoutVaultPass, RemoveUnusedSessionMarshallingHandlerPass,
    ReportMissingDependenciesPass, TestServiceContainerRealRefPass,
    TestServiceContainerWeakRefPass, TestStatePass, UnusedTagsPass,
};
use crate::dependency_injection::{FrameworkExtension, Platform, VirtualRequestStackPass};
use crate::resources::config;
use crate::{php_error, string_of};

/// The component bundles that `FrameworkBundle` requires after
/// `ServicesBundle`, in the order of its `#[RequiredBundle]` attributes:
/// the class, whether its absence is ignored, its own required bundles
/// and its constructor.
const COMPONENT_BUNDLES: [ComponentBundle; 32] = [
    ComponentBundle {
        class: symfony_routing::bundle::ROUTER_BUNDLE,
        ignore_on_invalid: false,
        required: symfony_routing::bundle::RouterBundle::required_bundles,
        new: || Arc::new(symfony_routing::bundle::RouterBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_cache::bundle::CACHE_BUNDLE,
        ignore_on_invalid: false,
        required: symfony_cache::bundle::CacheBundle::required_bundles,
        new: || Arc::new(symfony_cache::bundle::CacheBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_console_dependency_injection::CONSOLE_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_console_dependency_injection::ConsoleBundle::required_bundles,
        new: || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_asset::bundle::ASSET_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_asset::bundle::AssetBundle::required_bundles,
        new: || Arc::new(symfony_asset::bundle::AssetBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_serializer::bundle::SERIALIZER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_serializer::bundle::SerializerBundle::required_bundles,
        new: || Arc::new(symfony_serializer::bundle::SerializerBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_validator::bundle::VALIDATION_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_validator::bundle::ValidationBundle::required_bundles,
        new: || Arc::new(symfony_validator::bundle::ValidationBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_translation::bundle::TRANSLATION_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_translation::bundle::TranslationBundle::required_bundles,
        new: || Arc::new(symfony_translation::bundle::TranslationBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_web_link::bundle::WEB_LINK_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_web_link::bundle::WebLinkBundle::required_bundles,
        new: || Arc::new(symfony_web_link::bundle::WebLinkBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_lock::bundle::LOCK_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_lock::bundle::LockBundle::required_bundles,
        new: || Arc::new(symfony_lock::bundle::LockBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_messenger::bundle::MESSENGER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_messenger::bundle::MessengerBundle::required_bundles,
        new: || Arc::new(symfony_messenger::bundle::MessengerBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_semaphore::bundle::SEMAPHORE_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_semaphore::bundle::SemaphoreBundle::required_bundles,
        new: || Arc::new(symfony_semaphore::bundle::SemaphoreBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_workflow::bundle::WORKFLOW_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_workflow::bundle::WorkflowBundle::required_bundles,
        new: || Arc::new(symfony_workflow::bundle::WorkflowBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_remote_event::bundle::REMOTE_EVENT_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_remote_event::bundle::RemoteEventBundle::required_bundles,
        new: || Arc::new(symfony_remote_event::bundle::RemoteEventBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_html_sanitizer::bundle::HTML_SANITIZER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_html_sanitizer::bundle::HtmlSanitizerBundle::required_bundles,
        new: || Arc::new(symfony_html_sanitizer::bundle::HtmlSanitizerBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_type_info::bundle::TYPE_INFO_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_type_info::bundle::TypeInfoBundle::required_bundles,
        new: || Arc::new(symfony_type_info::bundle::TypeInfoBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_property_access::bundle::PROPERTY_ACCESS_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_property_access::bundle::PropertyAccessBundle::required_bundles,
        new: || Arc::new(symfony_property_access::bundle::PropertyAccessBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_property_info::bundle::PROPERTY_INFO_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_property_info::bundle::PropertyInfoBundle::required_bundles,
        new: || Arc::new(symfony_property_info::bundle::PropertyInfoBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_uid::bundle::UID_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_uid::bundle::UidBundle::required_bundles,
        new: || Arc::new(symfony_uid::bundle::UidBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_scheduler::bundle::SCHEDULER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_scheduler::bundle::SchedulerBundle::required_bundles,
        new: || Arc::new(symfony_scheduler::bundle::SchedulerBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_json_streamer::bundle::JSON_STREAMER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_json_streamer::bundle::JsonStreamerBundle::required_bundles,
        new: || Arc::new(symfony_json_streamer::bundle::JsonStreamerBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_asset_mapper::bundle::ASSET_MAPPER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_asset_mapper::bundle::AssetMapperBundle::required_bundles,
        new: || Arc::new(symfony_asset_mapper::bundle::AssetMapperBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_rate_limiter_dependency_injection::bundle::RATE_LIMITER_BUNDLE,
        ignore_on_invalid: true,
        required:
            symfony_rate_limiter_dependency_injection::bundle::RateLimiterBundle::required_bundles,
        new: || {
            Arc::new(symfony_rate_limiter_dependency_injection::bundle::RateLimiterBundle::bundle())
        },
    },
    ComponentBundle {
        class: symfony_webhook::bundle::WEBHOOK_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_webhook::bundle::WebhookBundle::required_bundles,
        new: || Arc::new(symfony_webhook::bundle::WebhookBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_http_client::bundle::HTTP_CLIENT_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_http_client::bundle::HttpClientBundle::required_bundles,
        new: || Arc::new(symfony_http_client::bundle::HttpClientBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_mailer::bundle::MAILER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_mailer::bundle::MailerBundle::required_bundles,
        new: || Arc::new(symfony_mailer::bundle::MailerBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_notifier::bundle::NOTIFIER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_notifier::bundle::NotifierBundle::required_bundles,
        new: || Arc::new(symfony_notifier::bundle::NotifierBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_process_dependency_injection::PROCESS_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_process_dependency_injection::ProcessBundle::required_bundles,
        new: || Arc::new(symfony_process_dependency_injection::ProcessBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_json_path::bundle::JSON_PATH_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_json_path::bundle::JsonPathBundle::required_bundles,
        new: || Arc::new(symfony_json_path::bundle::JsonPathBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_mime::bundle::MIME_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_mime::bundle::MimeBundle::required_bundles,
        new: || Arc::new(symfony_mime::bundle::MimeBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_object_mapper::bundle::OBJECT_MAPPER_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_object_mapper::bundle::ObjectMapperBundle::required_bundles,
        new: || Arc::new(symfony_object_mapper::bundle::ObjectMapperBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_key_management::bundle::KEY_MANAGEMENT_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_key_management::bundle::KeyManagementBundle::required_bundles,
        new: || Arc::new(symfony_key_management::bundle::KeyManagementBundle::bundle()),
    },
    ComponentBundle {
        class: symfony_json_schema::bundle::JSON_SCHEMA_BUNDLE,
        ignore_on_invalid: true,
        required: symfony_json_schema::bundle::JsonSchemaBundle::required_bundles,
        new: || Arc::new(symfony_json_schema::bundle::JsonSchemaBundle::bundle()),
    },
];

/// A bundle of [`COMPONENT_BUNDLES`].
struct ComponentBundle {
    class: &'static str,
    ignore_on_invalid: bool,
    required: fn() -> Vec<RequiredBundle>,
    new: fn() -> Arc<dyn BundleInterface>,
}

/// `class FrameworkBundle extends Bundle`: the subclass's state;
/// [`FrameworkBundle::new`] is `new FrameworkBundle()`.
#[derive(Debug, Clone, Default)]
pub struct FrameworkBundle {
    /// What the PHP runtime would report to the bundle's extension.
    platform: Platform,
}

impl FrameworkBundle {
    /// `FrameworkBundle::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle";

    /// `new FrameworkBundle()`, with the platform its extension sees.
    pub fn new(platform: Platform) -> Bundle<Self> {
        // The package's files exist before its extension loads them.
        config::embed_files();
        Bundle::new(Self::CLASS, Self { platform })
    }

    /// The `#[RequiredBundle]` attributes: `ServicesBundle`, the bundles of
    /// Routing and Cache, and those of the components that are installed.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        std::iter::once(RequiredBundle::new(SERVICES_BUNDLE, false))
            .chain(
                COMPONENT_BUNDLES
                    .iter()
                    .map(|bundle| RequiredBundle::new(bundle.class, bundle.ignore_on_invalid)),
            )
            .collect()
    }

    /// Declares to `classes` the bundles of the components that
    /// `FrameworkBundle` requires and that `classes` lacks, as PHP's
    /// autoloader finds them when all the components are installed.
    #[must_use]
    pub fn component_bundles(mut classes: BundleClasses) -> BundleClasses {
        for bundle in &COMPONENT_BUNDLES {
            if !classes.exists(bundle.class) {
                classes = classes.with(bundle.class, (bundle.required)(), bundle.new);
            }
        }
        classes
    }

    /// As [`component_bundles()`](Self::component_bundles), but only the
    /// bundles whose classes `registry` declares: the components that are
    /// installed for an application whose classes `registry` lists.
    #[must_use]
    pub fn installed_component_bundles(
        mut classes: BundleClasses,
        registry: &ClassRegistry,
    ) -> BundleClasses {
        for bundle in &COMPONENT_BUNDLES {
            if !classes.exists(bundle.class) && registry.class(bundle.class).is_some() {
                classes = classes.with(bundle.class, (bundle.required)(), bundle.new);
            }
        }
        classes
    }
}

/// The packages of the component extensions, so that a missing extension
/// can be reported with the package that provides it. "cache" is
/// deliberately absent, it is a hard requirement of this bundle and its
/// bundle is always registered, so suggesting to require it could never
/// help.
const EXTENSION_PACKAGES: [(&str, &str); 23] = [
    ("asset", "symfony/asset"),
    ("asset_mapper", "symfony/asset-mapper"),
    ("html_sanitizer", "symfony/html-sanitizer"),
    ("http_client", "symfony/http-client"),
    ("json_streamer", "symfony/json-streamer"),
    ("lock", "symfony/lock"),
    ("mailer", "symfony/mailer"),
    ("messenger", "symfony/messenger"),
    ("notifier", "symfony/notifier"),
    ("property_access", "symfony/property-access"),
    ("property_info", "symfony/property-info"),
    ("rate_limiter", "symfony/rate-limiter"),
    ("remote_event", "symfony/remote-event"),
    ("scheduler", "symfony/scheduler"),
    ("semaphore", "symfony/semaphore"),
    ("serializer", "symfony/serializer"),
    ("translation", "symfony/translation"),
    ("type_info", "symfony/type-info"),
    ("uid", "symfony/uid"),
    ("validation", "symfony/validator"),
    ("web_link", "symfony/web-link"),
    ("webhook", "symfony/webhook"),
    ("workflow", "symfony/workflow"),
];

/// `FormPass::class`.
pub const FORM_PASS: &str = "Symfony\\Component\\Form\\DependencyInjection\\FormPass";

/// `Symfony\Component\Form\FormEvents`.
const FORM_EVENTS: &str = "Symfony\\Component\\Form\\FormEvents";

/// `class_exists($class)` through the class registry.
fn class_exists(registry: &ClassRegistry, class: &str) -> bool {
    registry
        .class(class)
        .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
}

/// `$container->addCompilerPass($pass, $type, $priority)`.
fn add(container: &mut ContainerBuilder, pass: Pass, type_: PassType, priority: i64) -> Result<()> {
    container.add_compiler_pass(pass, type_, priority)?;
    Ok(())
}

/// `addCompilerPassIfExists($container, $class, $type, $priority)`: `new
/// $class()` through the class's constructor in the registry.
fn add_compiler_pass_if_exists(
    container: &mut ContainerBuilder,
    class: &str,
    type_: PassType,
    priority: i64,
) -> Result<()> {
    let registry = container.class_registry();
    if !class_exists(&registry, class) {
        return Ok(());
    }
    let constructor = registry.class(class).and_then(|c| c.constructor.clone());
    let Some(constructor) = constructor else {
        return Err(Error::logic(format!(
            "Instantiating \"{class}\" needs PHP code to run, which this build-time port does not do; the class metadata must give its constructor."
        )));
    };
    let pass = Pass::from_value(&constructor.call(&PhpArray::new())?).ok_or_else(|| {
        Error::logic(format!(
            "The constructor of \"{class}\" does not give a compiler pass."
        ))
    })?;
    add(container, pass, type_, priority)
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

impl BundleSubclass for FrameworkBundle {
    fn file_name(&self) -> String {
        "vendor://symfony/framework-bundle/FrameworkBundle.php".to_owned()
    }

    fn boot(bundle: &Bundle<Self>) -> Result<()> {
        let Some(container) = bundle.container() else {
            return Err(php_error(
                "Call to a member function getParameter() on null".to_owned(),
            ));
        };

        if container
            .get_parameter("kernel.http_method_override")?
            .is_truthy()
        {
            Request::enable_http_method_parameter_override();
        }

        if container.has_parameter("kernel.allowed_http_method_override") {
            let methods = match container.get_parameter("kernel.allowed_http_method_override")? {
                Value::Array(methods) => Some(methods.values().map(string_of).collect::<Vec<_>>()),
                _ => None,
            };
            Request::set_allowed_http_method_override(methods)
                .map_err(|e| Error::invalid_argument(e.message().to_string_lossy().into_owned()))?;
        }

        if container.has_parameter("kernel.trust_x_sendfile_type_header")
            && container
                .get_parameter("kernel.trust_x_sendfile_type_header")?
                .is_truthy()
        {
            binary_file_response::trust_x_sendfile_type_header();
        }

        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one statement per pass, in upstream's order"
    )]
    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        use PassType::{AfterRemoving, BeforeOptimization, BeforeRemoving};

        // parent::build($container) does nothing.
        let _ = bundle;

        // Rust only: the bundle's run-time classes get their Rust
        // constructors, as PHP's autoloader finds them once the bundle is
        // installed.
        let mut classes = (*container.class_registry()).clone();
        classes.adopt_implementations(&crate::run_time_classes());
        crate::moved_classes::register_aliases(&mut classes);
        container.set_class_registry(std::sync::Arc::new(classes));

        UndefinedExtensionHandler::add_packages(container, &EXTENSION_PACKAGES)?;

        let form_events = class_exists(&container.class_registry(), FORM_EVENTS);
        let form_aliases: &[(&str, &str)] = if form_events {
            &symfony_form::form_events::ALIASES
        } else {
            &[]
        };
        let aliases: PhpArray = KernelEvents::ALIASES
            .iter()
            .chain(form_aliases)
            .map(|(class, name)| (Key::from(*class), Value::from(*name)))
            .collect();
        add(
            container,
            Pass::new(AddEventAliasesPass::new(
                aliases,
                list(&[
                    KernelEvents::REQUEST,
                    KernelEvents::CONTROLLER,
                    KernelEvents::CONTROLLER_ARGUMENTS,
                    KernelEvents::RESPONSE,
                    KernelEvents::FINISH_REQUEST,
                ]),
                PhpArray::new(),
            )),
            BeforeOptimization,
            0,
        )?;

        add(
            container,
            Pass::new(AddBehaviorDescribingTagsPass::new(vec![
                "kernel.locale_aware".to_owned(),
            ])),
            BeforeOptimization,
            200,
        )?;
        add(
            container,
            Pass::new(FindCommandBundlesPass::new()),
            BeforeOptimization,
            0,
        )?;
        // must run before ResettableServicePass, registered by ServicesBundle with priority -32
        add(
            container,
            Pass::new(LoggerPass::new()),
            BeforeOptimization,
            -16,
        )?;
        add(
            container,
            Pass::new(RegisterControllerArgumentLocatorsPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RegisterCompiledExpressionLanguagesPass),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RemoveEmptyControllerArgumentLocatorsPass::new()),
            BeforeRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(RoutingResolverPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RoutingControllerPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(ProfilerPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(ControllerAttributesListenerPass::new()),
            BeforeRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(AddExpressionLanguageProvidersPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(FragmentRendererPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(ControllerArgumentValueResolverPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(DefaultCachePoolsPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(DefaultMessageBusPass::new()),
            BeforeOptimization,
            33,
        )?;
        add(
            container,
            Pass::new(ReportMissingDependenciesPass::new()),
            BeforeOptimization,
            0,
        )?;
        add_compiler_pass_if_exists(container, FORM_PASS, BeforeOptimization, 0)?;
        add(
            container,
            Pass::new(RegisterLocaleAwareServicesPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(TestServiceContainerWeakRefPass::new()),
            BeforeRemoving,
            -32,
        )?;
        add(
            container,
            Pass::new(TestServiceContainerRealRefPass::new()),
            AfterRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(TestStatePass::new()),
            BeforeRemoving,
            0,
        )?;
        // must run before CachePoolPass, which wires the pools this pass can still remove
        add(
            container,
            Pass::new(RegisterReverseContainerPass::new(true)),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RegisterReverseContainerPass::new(false)),
            AfterRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(RemoveUnusedSessionMarshallingHandlerPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RemoveSecretsLoaderWithoutVaultPass::new()),
            BeforeOptimization,
            0,
        )?;
        // must be registered after MonologBundle's LoggerChannelPass
        add(
            container,
            Pass::new(ErrorLoggerCompilerPass::new()),
            BeforeOptimization,
            -32,
        )?;
        add(
            container,
            Pass::new(VirtualRequestStackPass::new()),
            BeforeOptimization,
            0,
        )?;

        if container.get_parameter("kernel.debug")?.is_truthy() {
            add(
                container,
                Pass::new(AddDebugLogProcessorPass::new()),
                BeforeOptimization,
                2,
            )?;
            add(
                container,
                Pass::new(UnusedTagsPass::new()),
                AfterRemoving,
                0,
            )?;
            add(
                container,
                Pass::new(ContainerBuilderDebugDumpPass::new()),
                BeforeRemoving,
                -255,
            )?;
        }

        Ok(())
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(FrameworkExtension::new(
            bundle.subject().platform.clone(),
        ))))
    }
}
