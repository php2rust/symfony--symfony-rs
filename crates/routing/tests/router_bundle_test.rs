//! Port of Symfony\Component\Routing\Tests\RouterBundleTest.php, and
//! tests of the services that the bundle makes at run time.
//!
//! Upstream: symfony/routing Tests/RouterBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_routing::attribute::AsRouteLoader;
use php2rs_rustfony_routing::bundle::RouterBundle;
use php2rs_rustfony_routing::controller::redirect_controller;
use php2rs_rustfony_routing::dependency_injection::{LocalizedRoutesPass, register_classes};
use rstest::rstest;
use symfony_bundle_test::registry;
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::definition::{Configuration, ConfigurationInterface as _};
use symfony_dependency_injection::bundle_support::tree;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass,
};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition, ParameterBag, Result};

const SOME_ROUTE_LOADER: &str = "Symfony\\Component\\Routing\\Tests\\SomeRouteLoader";

/// `RouterBundleTest::load($config, $enabledLocales, $parameters)`.
fn load(
    config: PhpArray,
    enabled_locales: &[&str],
    parameters: PhpArray,
) -> Result<ContainerBuilder> {
    let mut parameters = parameters;
    parameters.union(&php_array![
        "kernel.debug" => false,
        "kernel.build_dir" => "/tmp",
        "kernel.project_dir" => "/app",
    ]);
    let mut bag = ParameterBag::env_placeholder(&parameters)?;
    // %env()% only becomes a placeholder once the bag has resolved it, which is what
    // LocalizedRoutesPass keys on to decide between a literal and a computed requirement
    let enabled_locales = enabled_locales
        .iter()
        .map(|locale| bag.resolve_value(&Value::from(*locale), &[]))
        .collect::<Result<Vec<_>>>()?;
    bag.set(
        "kernel.enabled_locales",
        Value::Array(PhpArray::list(enabled_locales)),
    )?;

    let mut container = ContainerBuilder::with_parameter_bag(bag);
    container.set_class_registry(registry(register_classes));
    let extension = RouterBundle::bundle().get_container_extension()?;
    container.register_extension(extension.unwrap_or_else(|| panic!("no extension")));
    container.load_from_extension("router", Some(config))?;

    MergeExtensionConfigurationPass::new().process(&mut container)?;
    LocalizedRoutesPass::new().process(&mut container)?;

    Ok(container)
}

fn loaded(config: PhpArray) -> ContainerBuilder {
    load(config, &[], PhpArray::new()).unwrap()
}

/// `$container->findDefinition('router.default')->getArgument(2)['strict_requirements']`.
fn strict_requirements(container: &ContainerBuilder) -> Value {
    let options = container
        .find_definition("router.default")
        .unwrap()
        .argument(2)
        .unwrap();
    tree::get(&options, "strict_requirements")
        .cloned()
        .unwrap_or_else(|| panic!("no such option"))
}

#[test]
fn testTheAttributeTagsARouteLoader() {
    let bag = ParameterBag::new(&php_array!["kernel.debug" => false]).unwrap();
    let mut container = ContainerBuilder::with_parameter_bag(bag);
    container.set_class_registry(registry(|registry: &mut ClassRegistry| {
        register_classes(registry);
        let mut class = ClassMetadata::class(SOME_ROUTE_LOADER);
        class.attributes = vec![AttributeMetadata {
            class: AsRouteLoader::CLASS.to_owned(),
            arguments: PhpArray::new(),
        }];
        registry.add_class(class);
    }));
    RouterBundle::bundle().build(&mut container).unwrap();
    container
        .register("some_route_loader", Some(SOME_ROUTE_LOADER))
        .unwrap()
        .set_autoconfigured(true);
    container
        .get_compiler_pass_config()
        .set_removing_passes(Vec::new());
    container.compile(false).unwrap();

    assert!(
        container
            .get_definition("some_route_loader")
            .unwrap()
            .has_tag("routing.route_loader")
    );
}

#[test]
fn testTheRouterIsOffUntilItIsConfigured() {
    // an auto-registered bundle is loaded with an empty configuration, which must not enable it
    assert!(!loaded(PhpArray::new()).has_definition("router.default"));
    assert!(!loaded(php_array!["enabled" => false]).has_definition("router.default"));
}

#[test]
fn testRouter() {
    let container = load(
        php_array![
            "resource" => "%kernel.project_dir%/config/routing.xml",
            "type" => "xml",
            "utf8" => true,
        ],
        &["fr", "en"],
        PhpArray::new(),
    )
    .unwrap();

    assert!(
        container.has("router"),
        "->registerRouterConfiguration() loads routing.xml"
    );
    let router = container.find_definition("router").unwrap();
    let project_dir = container.get_parameter("kernel.project_dir").unwrap();
    let project_dir = project_dir.to_php_string().unwrap();
    assert_eq!(
        Value::from(format!(
            "{}/config/routing.xml",
            project_dir.to_string_lossy()
        )),
        container.get_parameter("router.resource").unwrap(),
        "->registerRouterConfiguration() sets routing resource"
    );
    assert_eq!(
        Value::from("%router.resource%"),
        router.argument(1).unwrap(),
        "->registerRouterConfiguration() sets routing resource"
    );
    assert_eq!(
        Some(&Value::from("xml")),
        tree::get(&router.argument(2).unwrap(), "resource_type"),
        "->registerRouterConfiguration() sets routing resource type"
    );

    assert_eq!(
        Value::Array(php_array!["_locale" => "fr|en"]),
        container
            .get_definition("routing.loader")
            .unwrap()
            .argument(2)
            .unwrap()
    );
}

#[test]
fn testRouterOptionsResolveEnvVars() {
    let parameters = php_array!["env(ROUTER_FLAG)" => "0"];
    let container = load(
        php_array!["enabled" => "%env(bool:ROUTER_FLAG)%"],
        &[],
        parameters.clone(),
    )
    .unwrap();

    assert!(!container.has_definition("router.default"));

    let container = load(
        php_array!["resource" => "routes.php", "utf8" => "%env(bool:ROUTER_FLAG)%"],
        &[],
        parameters,
    )
    .unwrap();

    assert_eq!(
        Value::Array(PhpArray::new()),
        container
            .get_definition("routing.loader")
            .unwrap()
            .argument(1)
            .unwrap()
    );
}

/// The host and the scheme of the `router.request_context` service.
fn host_and_scheme(container: &ContainerBuilder) -> [Value; 2] {
    let request_context = container.get_definition("router.request_context").unwrap();
    [
        request_context.argument(1).unwrap(),
        request_context.argument(2).unwrap(),
    ]
}

#[test]
fn testRouterRequestContextInlinesHostAndScheme() {
    let container = load(
        php_array![
            "resource" => "%kernel.project_dir%/config/routing.xml",
            "type" => "xml",
            "utf8" => true,
        ],
        &["fr", "en"],
        PhpArray::new(),
    )
    .unwrap();

    // The host and scheme are inlined as plain values instead of being read through
    // ParameterBag::all() at runtime, which would eagerly resolve every env var and
    // fail during cache warmup when one of them is missing.
    assert_eq!(
        [Value::from("localhost"), Value::from("http")],
        host_and_scheme(&container)
    );
}

#[test]
fn testRouterRequestContextUsesHostAndSchemeParameters() {
    let container = load(
        php_array!["resource" => "%kernel.project_dir%/config/routing.xml"],
        &[],
        php_array![
            "router.request_context.host" => "example.com",
            "router.request_context.scheme" => "https",
        ],
    )
    .unwrap();

    assert_eq!(
        [Value::from("example.com"), Value::from("https")],
        host_and_scheme(&container)
    );
}

#[test]
fn testRouterEnabledLocalesWithEnvPlaceholders() {
    let container = load(
        php_array!["resource" => "%kernel.project_dir%/config/routing.xml"],
        &["%env(ROUTER_ENABLED_LOCALE)%", "fr"],
        PhpArray::new(),
    )
    .unwrap();

    let requirements = container
        .get_definition("routing.loader")
        .unwrap()
        .argument(2)
        .unwrap();
    let requirement_definition = tree::get(&requirements, "_locale")
        .and_then(Definition::from_value)
        .expect("a definition");
    assert_eq!(Value::from("implode"), requirement_definition.factory());
    assert_eq!(
        Value::from("|"),
        requirement_definition.argument(0).unwrap()
    );

    let array_map = requirement_definition.argument(1).unwrap();
    let array_map = Definition::from_value(&array_map).expect("a definition");
    assert_eq!(Value::from("array_map"), array_map.factory());
    assert_eq!(Value::from("preg_quote"), array_map.argument(0).unwrap());
}

#[test]
fn testTheRedirectControllerIsCreatedForEachUse() {
    let container = loaded(php_array!["resource" => "%kernel.project_dir%/config/routing.php"]);

    assert!(
        !container
            .get_definition(redirect_controller::CLASS)
            .unwrap()
            .is_shared()
    );
}

#[test]
fn testRouterRequiresResourceOption() {
    let e = load(php_array!["enabled" => true], &[], PhpArray::new())
        .map(drop)
        .expect_err("an InvalidConfigurationException");
    assert_eq!(
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
        e.class()
    );
    let message = "The child config \"resource\" under \"router\" must be configured.";
    assert!(e.message().contains(message), "{}", e.message());
}

#[rstest]
#[case::debug(true, Value::Bool(true))]
#[case::no_debug(false, Value::Null)]
fn testStrictRequirementsFollowTheDebugModeByDefault(#[case] debug: bool, #[case] expected: Value) {
    let container = load(
        php_array!["resource" => "%kernel.project_dir%/config/routing.php"],
        &[],
        php_array!["kernel.debug" => debug],
    )
    .unwrap();

    assert_eq!(expected, strict_requirements(&container));
}

#[rstest]
#[case::on_in_debug(Value::Bool(true), true)]
#[case::off_in_debug(Value::Bool(false), true)]
#[case::unset_in_debug(Value::Null, true)]
#[case::on(Value::Bool(true), false)]
#[case::off(Value::Bool(false), false)]
#[case::unset(Value::Null, false)]
fn testAnExplicitStrictRequirementsValueIsKept(#[case] strict: Value, #[case] debug: bool) {
    let container = load(
        php_array![
            "resource" => "%kernel.project_dir%/config/routing.php",
            "strict_requirements" => strict.clone(),
        ],
        &[],
        php_array!["kernel.debug" => debug],
    )
    .unwrap();

    assert_eq!(strict, strict_requirements(&container));
}

#[test]
fn testTheJsonSchemaDescribesTheConfiguration() {
    let tree = Configuration::new(Arc::new(RouterBundle), None, "router")
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();
    let schema = JsonSchemaDumper::default().dump_node(&tree).unwrap();

    let any_of = tree::at(&schema, "anyOf");
    let options = tree::get_index(&any_of, 0).expect("an object schema");
    let properties = tree::get(options, "properties").expect("properties");
    assert!(tree::isset(properties, "resource"));
}
