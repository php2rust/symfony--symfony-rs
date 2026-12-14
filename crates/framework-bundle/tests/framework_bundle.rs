//! Tests of `FrameworkBundle`: the passes `build()` registers, with their
//! types and priorities, the optional passes the class registry gives,
//! and what `boot()` sets. Upstream has no unit test of the bundle (its
//! functional tests boot whole kernels); these check the port against
//! FrameworkBundle.php's `build()` and `boot()`.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassConfig};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{
    Container, ContainerBuilder, ContainerInterface, ParameterBag, Result,
};
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::Platform;
use symfony_framework_bundle::framework_bundle::optional_passes;
use symfony_http_foundation::request::Request;

/// The short names of `passes`, leaving out those in `defaults`.
fn added(passes: &[Pass], defaults: &[Pass]) -> Vec<String> {
    passes
        .iter()
        .filter(|p| !defaults.iter().any(|d| d.ptr_eq(p)))
        .map(|p| {
            let class = p.class();
            class.rsplit('\\').next().unwrap_or_default().to_owned()
        })
        .collect()
}

/// The passes `build()` adds, by type: before optimization, before
/// removing, after removing.
fn built(debug: bool, registry: ClassRegistry) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", debug).unwrap();
    let config: PassConfig = container.get_compiler_pass_config().clone();
    let bundle = FrameworkBundle::new(Platform::default());
    bundle.build(&mut container).unwrap();
    let after = container.get_compiler_pass_config();
    (
        added(
            &after.get_before_optimization_passes(),
            &config.get_before_optimization_passes(),
        ),
        added(
            &after.get_before_removing_passes(),
            &config.get_before_removing_passes(),
        ),
        added(
            &after.get_after_removing_passes(),
            &config.get_after_removing_passes(),
        ),
    )
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn build_adds_the_passes_in_upstream_order() {
    let (before_optimization, before_removing, after_removing) = built(false, ClassRegistry::new());
    assert_eq!(
        names(&[
            "AddBehaviorDescribingTagsPass",
            "CachePoolPass",
            "AddEventAliasesPass",
            "AssetsContextPass",
            "RegisterControllerArgumentLocatorsPass",
            "RoutingResolverPass",
            "RoutingControllerPass",
            "ProfilerPass",
            "AddExpressionLanguageProvidersPass",
            "FragmentRendererPass",
            "ControllerArgumentValueResolverPass",
            "RegisterLocaleAwareServicesPass",
            "RegisterReverseContainerPass",
            "RemoveUnusedSessionMarshallingHandlerPass",
            "VirtualRequestStackPass",
            "DeprecateJsonStreamerValueTransformerTagPass",
            "JsonPathPass",
            "LoggerPass",
            "ErrorLoggerCompilerPass",
        ]),
        before_optimization
    );
    assert_eq!(
        names(&[
            "TranslationLintCommandPass",
            "RemoveEmptyControllerArgumentLocatorsPass",
            "ControllerAttributesListenerPass",
            "TranslationUpdateCommandPass",
            "TestServiceContainerWeakRefPass",
        ]),
        before_removing
    );
    assert_eq!(
        names(&[
            "CachePoolClearerPass",
            "CachePoolPrunerPass",
            "TestServiceContainerRealRefPass",
            "RegisterReverseContainerPass",
        ]),
        after_removing
    );
}

#[test]
fn build_adds_the_debug_passes_when_kernel_debug_is_set() {
    let (before_optimization, before_removing, after_removing) = built(true, ClassRegistry::new());
    assert_eq!(
        Some(&"AddDebugLogProcessorPass".to_owned()),
        before_optimization.get(2)
    );
    // No .kernel.config_dir: no PhpConfigReferenceDumpPass.
    assert!(
        !before_optimization
            .iter()
            .any(|p| p == "PhpConfigReferenceDumpPass")
    );
    assert_eq!(
        names(&[
            "TranslationLintCommandPass",
            "RemoveEmptyControllerArgumentLocatorsPass",
            "ControllerAttributesListenerPass",
            "TranslationUpdateCommandPass",
            "CacheCollectorPass",
            "TestServiceContainerWeakRefPass",
            "ContainerBuilderDebugDumpPass",
        ]),
        before_removing
    );
    assert_eq!(Some(&"UnusedTagsPass".to_owned()), after_removing.last());
}

#[test]
fn build_adds_the_reference_dump_pass_with_the_config_dir() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", true).unwrap();
    container
        .set_parameter(".kernel.config_dir", "/app/config")
        .unwrap();
    container
        .set_parameter(".kernel.bundles_definition", Value::Array(PhpArray::new()))
        .unwrap();
    FrameworkBundle::new(Platform::default())
        .build(&mut container)
        .unwrap();
    let passes = container
        .get_compiler_pass_config()
        .get_before_optimization_passes();
    assert!(
        passes
            .iter()
            .any(|p| p.class().ends_with("\\PhpConfigReferenceDumpPass"))
    );
}

/// A pass of a component this port does not link.
struct ApplicationPass(&'static str);

impl CompilerPassInterface for ApplicationPass {
    fn class(&self) -> &str {
        self.0
    }

    fn process(&mut self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }
}

#[test]
fn build_adds_the_passes_the_class_registry_knows() {
    let mut registry = ClassRegistry::new();
    for class in [
        optional_passes::FORM_PASS,
        optional_passes::TRANSLATOR_PATHS_PASS,
    ] {
        registry.add_class(
            ClassMetadata::class(class)
                .with_constructor(move |_| Ok(Pass::new(ApplicationPass(class)).to_value())),
        );
    }
    let (before_optimization, _, after_removing) = built(false, registry);
    let form = before_optimization.iter().position(|p| p == "FormPass");
    let locale = before_optimization
        .iter()
        .position(|p| p == "RegisterLocaleAwareServicesPass");
    // FormPass comes right before RegisterLocaleAwareServicesPass.
    assert_eq!(form.map(|f| f + 1), locale);
    assert_eq!(
        Some(&"TranslatorPathsPass".to_owned()),
        after_removing.first()
    );
}

#[test]
fn build_fails_on_a_known_pass_without_constructor() {
    let mut registry = ClassRegistry::new();
    // The scheduler is not ported, so no constructor of its pass is registered.
    registry.add_class(ClassMetadata::class(
        optional_passes::ADD_SCHEDULE_MESSENGER_PASS,
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", false).unwrap();
    let error = FrameworkBundle::new(Platform::default())
        .build(&mut container)
        .unwrap_err();
    assert_eq!(
        "Instantiating \"Symfony\\Component\\Scheduler\\DependencyInjection\\AddScheduleMessengerPass\" needs PHP code to run, which this build-time port does not do; the class metadata must give its constructor.",
        error.message()
    );
}

#[test]
fn boot_sets_the_request_statics_from_the_parameters() {
    let parameters = php_array![
        "kernel.http_method_override" => true,
        "kernel.allowed_http_method_override" => Value::Array(PhpArray::list([
            Value::from("PUT"),
            Value::from("DELETE"),
        ])),
    ];
    let container: Arc<dyn ContainerInterface> =
        Container::new(Some(ParameterBag::new(&parameters).unwrap()));
    let bundle = FrameworkBundle::new(Platform::default());
    bundle.set_container(Some(container));
    bundle.boot().unwrap();

    assert!(Request::get_http_method_parameter_override());
    assert_eq!(
        Some(vec!["PUT".into(), "DELETE".into()]),
        Request::get_allowed_http_method_override()
    );
}

#[test]
fn boot_rejects_overriding_get() {
    let parameters = php_array![
        "kernel.http_method_override" => false,
        "kernel.allowed_http_method_override" => Value::Array(PhpArray::list([Value::from("GET")])),
    ];
    let container: Arc<dyn ContainerInterface> =
        Container::new(Some(ParameterBag::new(&parameters).unwrap()));
    let bundle = FrameworkBundle::new(Platform::default());
    bundle.set_container(Some(container));
    let error = bundle.boot().unwrap_err();
    assert_eq!(
        "The HTTP methods \"GET\", \"HEAD\", \"CONNECT\", and \"TRACE\" cannot be overridden.",
        error.message()
    );
}

#[test]
fn the_bundle_requires_the_services_and_console_bundles() {
    let required = FrameworkBundle::required_bundles();
    assert_eq!(2, required.len());
    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Kernel\\ServicesBundle",
        required[0].class
    );
    assert!(!required[0].ignore_on_invalid);
    assert_eq!(
        "Symfony\\Component\\Console\\ConsoleBundle",
        required[1].class
    );
    assert!(required[1].ignore_on_invalid);
}

#[test]
fn the_bundle_gives_the_framework_extension() {
    let bundle = FrameworkBundle::new(Platform::default());
    let extension = bundle.get_container_extension().unwrap().unwrap();
    assert_eq!("framework", extension.get_alias());
    assert_eq!("FrameworkBundle", bundle.get_name());
}
