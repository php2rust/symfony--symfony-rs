//! Port of Symfony\Bundle\FrameworkBundle\FrameworkBundle.php: the bundle,
//! which registers the framework's compiler passes and the `framework`
//! extension, and sets the `Request` and `BinaryFileResponse` statics
//! from the container's parameters when it boots.
//!
//! What PHP decides with `class_exists()` in `addCompilerPassIfExists()`
//! is decided by the container's class registry (the autoloader of a
//! converted application): the pass is added when the registry knows its
//! class, whose constructor must give the pass. The passes of components
//! this port links (routing, http-kernel, framework-bundle) always exist,
//! so they are added directly; the passes of components not ported here
//! (translation, validator, serializer, property-info, form, workflow,
//! mime, messenger, http-client, scheduler, json-streamer, object-mapper)
//! come from the registry. symfony-config has no
//! `ClassExistenceResource`, so `addCompilerPassIfExists()` tracks no
//! resource (see symfony-dependency-injection's `ContainerBuilder`).
//! `WorkflowEvents::ALIASES` is not merged: symfony/workflow is not
//! ported.
//!
//! `boot()` does not set `$_ENV['DOCTRINE_DEPRECATIONS']` (a bundle cannot
//! reach the kernel's globals, and Rust cannot change the process
//! environment safely while other threads run), and does not configure an
//! `ErrorHandler` (symfony/error-handler is not ported, so there is no
//! handler for `debug.error_handler_configurator` to configure).
//! `considerProfilerEnabled()` reads `$GLOBALS['app']` and `$_SERVER`,
//! which a build-time port does not have; it is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle FrameworkBundle.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, Value};
use symfony_cache::dependency_injection::{
    CacheCollectorPass, CachePoolClearerPass, CachePoolPass, CachePoolPrunerPass,
};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_dependency_injection::compiler::{
    AddBehaviorDescribingTagsPass, Pass, PassType, RegisterReverseContainerPass,
};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{RequiredBundle, SERVICES_BUNDLE};
use symfony_dependency_injection::parameter_bag::unescape_value;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};
use symfony_event_dispatcher::dependency_injection::AddEventAliasesPass;
use symfony_http_foundation::binary_file_response;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::dependency_injection::{
    ControllerArgumentValueResolverPass, ControllerAttributesListenerPass, FragmentRendererPass,
    LoggerPass, RegisterControllerArgumentLocatorsPass, RegisterLocaleAwareServicesPass,
    RemoveEmptyControllerArgumentLocatorsPass,
};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_routing::dependency_injection::{
    AddExpressionLanguageProvidersPass, RoutingControllerPass, RoutingResolverPass,
};

use crate::dependency_injection::compiler::{
    AddDebugLogProcessorPass, AssetsContextPass, ContainerBuilderDebugDumpPass,
    DeprecateJsonStreamerValueTransformerTagPass, ErrorLoggerCompilerPass, JsonPathPass,
    PhpConfigReferenceDumpPass, ProfilerPass, RemoveUnusedSessionMarshallingHandlerPass,
    TestServiceContainerRealRefPass, TestServiceContainerWeakRefPass, TranslationLintCommandPass,
    TranslationUpdateCommandPass, UnusedTagsPass,
};
use crate::dependency_injection::{FrameworkExtension, Platform, VirtualRequestStackPass};
use crate::php_error;
use crate::resources::config;

/// `ConsoleBundle::class`.
const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";

/// The passes of components this port does not link, by class: added
/// when the class registry knows them. In `build()` order.
pub mod optional_passes {
    /// `DataCollectorTranslatorPass::class`.
    pub const DATA_COLLECTOR_TRANSLATOR_PASS: &str =
        "Symfony\\Component\\Translation\\DependencyInjection\\DataCollectorTranslatorPass";
    /// `AddConstraintValidatorsPass::class`.
    pub const ADD_CONSTRAINT_VALIDATORS_PASS: &str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AddConstraintValidatorsPass";
    /// `AddValidatorInitializersPass::class`.
    pub const ADD_VALIDATOR_INITIALIZERS_PASS: &str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AddValidatorInitializersPass";
    /// `Validator\DependencyInjection\AttributeMetadataPass::class`.
    pub const ATTRIBUTE_METADATA_PASS: &str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AttributeMetadataPass";
    /// `TranslatorPass::class`.
    pub const TRANSLATOR_PASS: &str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslatorPass";
    /// `TranslatorPathsPass::class`.
    pub const TRANSLATOR_PATHS_PASS: &str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslatorPathsPass";
    /// `LoggingTranslatorPass::class`.
    pub const LOGGING_TRANSLATOR_PASS: &str =
        "Symfony\\Component\\Translation\\DependencyInjection\\LoggingTranslatorPass";
    /// `TranslationExtractorPass::class`.
    pub const TRANSLATION_EXTRACTOR_PASS: &str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslationExtractorPass";
    /// `TranslationDumperPass::class`.
    pub const TRANSLATION_DUMPER_PASS: &str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslationDumperPass";
    /// `SerializerPass::class`.
    pub const SERIALIZER_PASS: &str =
        "Symfony\\Component\\Serializer\\DependencyInjection\\SerializerPass";
    /// `NamedSerializerNestedNormalizersPass::class`.
    pub const NAMED_SERIALIZER_NESTED_NORMALIZERS_PASS: &str =
        "Symfony\\Component\\Serializer\\DependencyInjection\\NamedSerializerNestedNormalizersPass";
    /// `Serializer\DependencyInjection\AttributeMetadataPass::class`.
    pub const SERIALIZER_ATTRIBUTE_METADATA_PASS: &str =
        "Symfony\\Component\\Serializer\\DependencyInjection\\AttributeMetadataPass";
    /// `PropertyInfoPass::class`.
    pub const PROPERTY_INFO_PASS: &str =
        "Symfony\\Component\\PropertyInfo\\DependencyInjection\\PropertyInfoPass";
    /// `PropertyInfoConstructorPass::class`.
    pub const PROPERTY_INFO_CONSTRUCTOR_PASS: &str =
        "Symfony\\Component\\PropertyInfo\\DependencyInjection\\PropertyInfoConstructorPass";
    /// `FormPass::class`.
    pub const FORM_PASS: &str = "Symfony\\Component\\Form\\DependencyInjection\\FormPass";
    /// `WorkflowGuardListenerPass::class`.
    pub const WORKFLOW_GUARD_LISTENER_PASS: &str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowGuardListenerPass";
    /// `WorkflowValidatorPass::class`.
    pub const WORKFLOW_VALIDATOR_PASS: &str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowValidatorPass";
    /// `AddMimeTypeGuesserPass::class`.
    pub const ADD_MIME_TYPE_GUESSER_PASS: &str =
        "Symfony\\Component\\Mime\\DependencyInjection\\AddMimeTypeGuesserPass";
    /// `AddScheduleMessengerPass::class`.
    pub const ADD_SCHEDULE_MESSENGER_PASS: &str =
        "Symfony\\Component\\Scheduler\\DependencyInjection\\AddScheduleMessengerPass";
    /// `MessengerPass::class`.
    pub const MESSENGER_PASS: &str =
        "Symfony\\Component\\Messenger\\DependencyInjection\\MessengerPass";
    /// `HttpClientPass::class`.
    pub const HTTP_CLIENT_PASS: &str =
        "Symfony\\Component\\HttpClient\\DependencyInjection\\HttpClientPass";
    /// `AddAutoMappingConfigurationPass::class`.
    pub const ADD_AUTO_MAPPING_CONFIGURATION_PASS: &str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AddAutoMappingConfigurationPass";
    /// `StreamablePass::class`.
    pub const STREAMABLE_PASS: &str =
        "Symfony\\Component\\JsonStreamer\\DependencyInjection\\StreamablePass";
    /// `TransformerPass::class`.
    pub const TRANSFORMER_PASS: &str =
        "Symfony\\Component\\JsonStreamer\\DependencyInjection\\TransformerPass";
    /// `ReverseMappingPass::class`.
    pub const REVERSE_MAPPING_PASS: &str =
        "Symfony\\Component\\ObjectMapper\\DependencyInjection\\ReverseMappingPass";
    /// `WorkflowDebugPass::class`.
    pub const WORKFLOW_DEBUG_PASS: &str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowDebugPass";
}

use optional_passes as optional;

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

    /// `#[RequiredBundle(ServicesBundle::class)]` and
    /// `#[RequiredBundle(ConsoleBundle::class, ignoreOnInvalid: true)]`.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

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

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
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

        // Instantiate the mime_types service so its setDefault() call fires.
        // The service is made public by AddMimeTypeGuesserPass only when custom guessers are tagged.
        //
        // The kernel's container here is the compiled ContainerBuilder,
        // which keeps the definition of a private service that other
        // services reference; PHP's is the dumped container, whose has()
        // is false for such a removed id.
        let removed = container
            .as_container()
            .is_some_and(|c| c.get_removed_ids().iter().any(|id| id == "mime_types"));
        if container.has("mime_types") && !removed {
            container.get("mime_types", InvalidBehavior::Exception)?;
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
        container.set_class_registry(std::sync::Arc::new(classes));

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
            Pass::new(AssetsContextPass::new()),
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
        add_compiler_pass_if_exists(
            container,
            optional::DATA_COLLECTOR_TRANSLATOR_PASS,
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
        for class in [
            optional::ADD_CONSTRAINT_VALIDATORS_PASS,
            optional::ADD_VALIDATOR_INITIALIZERS_PASS,
            optional::ATTRIBUTE_METADATA_PASS,
        ] {
            add_compiler_pass_if_exists(container, class, BeforeOptimization, 0)?;
        }
        add(
            container,
            Pass::new(TranslationLintCommandPass::new()),
            BeforeRemoving,
            10,
        )?;
        // must be registered as late as possible to get access to all Twig paths registered in
        // twig.template_iterator definition
        add_compiler_pass_if_exists(
            container,
            optional::TRANSLATOR_PASS,
            BeforeOptimization,
            -32,
        )?;
        add_compiler_pass_if_exists(container, optional::TRANSLATOR_PATHS_PASS, AfterRemoving, 0)?;
        add_compiler_pass_if_exists(
            container,
            optional::LOGGING_TRANSLATOR_PASS,
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(AddExpressionLanguageProvidersPass::new()),
            BeforeOptimization,
            0,
        )?;
        add_compiler_pass_if_exists(
            container,
            optional::TRANSLATION_EXTRACTOR_PASS,
            BeforeOptimization,
            0,
        )?;
        add_compiler_pass_if_exists(
            container,
            optional::TRANSLATION_DUMPER_PASS,
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(FragmentRendererPass::new()),
            BeforeOptimization,
            0,
        )?;
        add_compiler_pass_if_exists(container, optional::SERIALIZER_PASS, BeforeOptimization, 0)?;
        add_compiler_pass_if_exists(
            container,
            optional::NAMED_SERIALIZER_NESTED_NORMALIZERS_PASS,
            BeforeRemoving,
            0,
        )?;
        for class in [
            optional::SERIALIZER_ATTRIBUTE_METADATA_PASS,
            optional::PROPERTY_INFO_PASS,
            optional::PROPERTY_INFO_CONSTRUCTOR_PASS,
        ] {
            add_compiler_pass_if_exists(container, class, BeforeOptimization, 0)?;
        }
        add(
            container,
            Pass::new(ControllerArgumentValueResolverPass::new()),
            BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(CachePoolPass::new()),
            BeforeOptimization,
            32,
        )?;
        add(
            container,
            Pass::new(CachePoolClearerPass::new()),
            AfterRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(CachePoolPrunerPass::new()),
            AfterRemoving,
            0,
        )?;
        for class in [
            optional::FORM_PASS,
            optional::WORKFLOW_GUARD_LISTENER_PASS,
            optional::WORKFLOW_VALIDATOR_PASS,
        ] {
            add_compiler_pass_if_exists(container, class, BeforeOptimization, 0)?;
        }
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
        for class in [
            optional::ADD_MIME_TYPE_GUESSER_PASS,
            optional::ADD_SCHEDULE_MESSENGER_PASS,
            optional::MESSENGER_PASS,
            optional::HTTP_CLIENT_PASS,
            optional::ADD_AUTO_MAPPING_CONFIGURATION_PASS,
        ] {
            add_compiler_pass_if_exists(container, class, BeforeOptimization, 0)?;
        }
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
        add(
            container,
            Pass::new(TranslationUpdateCommandPass::new()),
            BeforeRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(DeprecateJsonStreamerValueTransformerTagPass::new()),
            BeforeOptimization,
            0,
        )?;
        for class in [
            optional::STREAMABLE_PASS,
            optional::TRANSFORMER_PASS,
            optional::REVERSE_MAPPING_PASS,
        ] {
            add_compiler_pass_if_exists(container, class, BeforeOptimization, 0)?;
        }
        add(
            container,
            Pass::new(JsonPathPass::new()),
            BeforeOptimization,
            0,
        )?;

        if container.get_parameter("kernel.debug")?.is_truthy() {
            if container.has_parameter(".kernel.config_dir")
                && container.has_parameter(".kernel.bundles_definition")
            {
                let config_dir = string_of(&unescape_value(
                    &container.get_parameter(".kernel.config_dir")?,
                ));
                let bundles_definition = match container
                    .get_parameter(".kernel.bundles_definition")?
                {
                    Value::Array(definition) => definition,
                    other => {
                        return Err(Error::new(
                            symfony_dependency_injection::ErrorKind::Other("TypeError".to_owned()),
                            format!(
                                "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\PhpConfigReferenceDumpPass::__construct(): Argument #2 ($bundlesDefinition) must be of type array, {} given",
                                other.debug_type()
                            ),
                        ));
                    }
                };
                add(
                    container,
                    Pass::new(PhpConfigReferenceDumpPass::new(
                        format!("{config_dir}/reference.php"),
                        bundles_definition,
                    )),
                    BeforeOptimization,
                    0,
                )?;
            }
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
            add(
                container,
                Pass::new(CacheCollectorPass::new()),
                BeforeRemoving,
                0,
            )?;
            add_compiler_pass_if_exists(
                container,
                optional::WORKFLOW_DEBUG_PASS,
                BeforeOptimization,
                0,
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
