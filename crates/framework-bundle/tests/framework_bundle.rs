//! Tests of `FrameworkBundle`: the passes `build()` registers, with their
//! types and priorities, the optional passes the class registry gives,
//! and what `boot()` sets. Upstream has no unit test of the bundle (its
//! functional tests boot whole kernels); these check the port against
//! FrameworkBundle.php's `build()` and `boot()`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::Platform;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{Pass, PassConfig};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{Container, ContainerBuilder, ContainerInterface, ParameterBag};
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
            "DefaultMessageBusPass",
            "AddEventAliasesPass",
            "FindCommandBundlesPass",
            "RegisterControllerArgumentLocatorsPass",
            "RegisterCompiledExpressionLanguagesPass",
            "RoutingResolverPass",
            "RoutingControllerPass",
            "ProfilerPass",
            "AddExpressionLanguageProvidersPass",
            "FragmentRendererPass",
            "ControllerArgumentValueResolverPass",
            "DefaultCachePoolsPass",
            "ReportMissingDependenciesPass",
            "RegisterLocaleAwareServicesPass",
            "RegisterReverseContainerPass",
            "RemoveUnusedSessionMarshallingHandlerPass",
            "RemoveSecretsLoaderWithoutVaultPass",
            "VirtualRequestStackPass",
            "LoggerPass",
            "ErrorLoggerCompilerPass",
        ]),
        before_optimization
    );
    assert_eq!(
        names(&[
            "RemoveEmptyControllerArgumentLocatorsPass",
            "ControllerAttributesListenerPass",
            "TestStatePass",
            "TestServiceContainerWeakRefPass",
        ]),
        before_removing
    );
    assert_eq!(
        names(&[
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
    assert_eq!(
        names(&[
            "RemoveEmptyControllerArgumentLocatorsPass",
            "ControllerAttributesListenerPass",
            "TestStatePass",
            "TestServiceContainerWeakRefPass",
            "ContainerBuilderDebugDumpPass",
        ]),
        before_removing
    );
    assert_eq!(Some(&"UnusedTagsPass".to_owned()), after_removing.last());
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
fn the_bundle_requires_the_services_bundle_and_the_component_bundles() {
    let required = FrameworkBundle::required_bundles();
    // ServicesBundle, RouterBundle and CacheBundle are hard requirements.
    let hard: Vec<&str> = required
        .iter()
        .filter(|bundle| !bundle.ignore_on_invalid)
        .map(|bundle| &*bundle.class)
        .collect();
    assert_eq!(
        [
            "Symfony\\Component\\DependencyInjection\\Kernel\\ServicesBundle",
            "Symfony\\Component\\Routing\\RouterBundle",
            "Symfony\\Component\\Cache\\CacheBundle",
        ]
        .as_slice(),
        hard
    );
    assert_eq!(33, required.len());
    assert_eq!(
        "Symfony\\Component\\Console\\ConsoleBundle",
        required[3].class
    );
}

#[test]
fn the_bundle_gives_the_framework_extension() {
    let bundle = FrameworkBundle::new(Platform::default());
    let extension = bundle.get_container_extension().unwrap().unwrap();
    assert_eq!("framework", extension.get_alias());
    assert_eq!("FrameworkBundle", bundle.get_name());
}
