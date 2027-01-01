//! The constructors of the bridge's run-time Twig services
//! ([`php2rs_rustfony_twig_bundle::bridge_services`]): the extensions they add to
//! the `twig` service, the `router` service behind `path()`, and
//! `AppVariable::setRequestStack()`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_twig_bundle::bridge_services::PROFILE;
use php2rs_rustfony_twig_bundle::command::lint_command;
use php2rs_rustfony_twig_bundle::register_classes;
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::bundle_support::service::Service;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::callable_of;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::url_helper::UrlHelper;
use symfony_http_foundation::url_helper_object::UrlHelperObject;
use symfony_twig_bridge::command::debug_command;
use symfony_twig_bridge::event_listener::template_attribute_listener;
use symfony_twig_bridge::extension::{
    EmojiExtension, HttpFoundationExtension, HttpKernelExtension, ProfilerExtension,
    RoutingExtension, TranslationExtension, WorkflowExtension,
};
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_workflow::Registry;

fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
}

fn construct(
    registry: &ClassRegistry,
    class: &str,
    arguments: &PhpArray,
) -> symfony_dependency_injection::Result<Value> {
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
}

/// A `router` service: `generate()` gives `/<name>` and the reference type,
/// and throws `RouteNotFoundException` for `missing`.
#[derive(Debug)]
struct FakeRouter;

impl PhpObject for FakeRouter {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Routing\\Router"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["generate".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name != "generate" {
            return None;
        }
        let route = arguments[0].to_php_string().unwrap();
        if route.as_bytes() == b"missing" {
            return Some(Err(Thrown::new(
                "Symfony\\Component\\Routing\\Exception\\RouteNotFoundException",
                PhpString::from(
                    "Unable to generate a URL for the named route \"missing\" as such route does not exist.",
                ),
                0,
            )));
        }
        let reference_type = php2rs_compatibility_tools::value::ops::to_int(&arguments[2]);
        Some(Ok(Value::String(PhpString::from(format!(
            "/{}#{reference_type}",
            route.to_string_lossy()
        )))))
    }
}

fn twig(registry: &ClassRegistry, extensions: Vec<Value>) -> Arc<EnvironmentObject> {
    let loader = construct(registry, "Twig\\Loader\\FilesystemLoader", &PhpArray::new()).unwrap();
    let twig = construct(registry, "Twig\\Environment", &php_array![0 => loader]).unwrap();
    let object = twig.as_object().unwrap();
    for extension in extensions {
        object
            .call_method("addExtension", &[extension])
            .unwrap()
            .unwrap();
    }
    EnvironmentObject::of(&twig).unwrap()
}

#[test]
fn the_extensions_are_added_to_the_environment() {
    let registry = registry();
    let profile = construct(&registry, PROFILE, &PhpArray::new()).unwrap();
    let url_helper = UrlHelperObject::value(UrlHelper::new(RequestStack::default(), None));
    let extensions = vec![
        construct(
            &registry,
            ProfilerExtension::CLASS,
            &php_array![0 => profile, 1 => Value::Null],
        )
        .unwrap(),
        construct(
            &registry,
            TranslationExtension::CLASS,
            &php_array![0 => Value::Null],
        )
        .unwrap(),
        construct(
            &registry,
            RoutingExtension::CLASS,
            &php_array![0 => Value::Object(Arc::new(FakeRouter))],
        )
        .unwrap(),
        construct(&registry, HttpKernelExtension::CLASS, &PhpArray::new()).unwrap(),
        construct(
            &registry,
            HttpFoundationExtension::CLASS,
            &php_array![0 => url_helper],
        )
        .unwrap(),
    ];
    let twig = twig(&registry, extensions);
    let classes = [
        ProfilerExtension::CLASS,
        TranslationExtension::CLASS,
        RoutingExtension::CLASS,
        HttpKernelExtension::CLASS,
        HttpFoundationExtension::CLASS,
    ];
    let found = twig
        .with_environment(|environment| {
            Ok(classes.map(|class| environment.extension(class).is_ok()))
        })
        .unwrap();
    assert_eq!([true; 5], found);
}

#[test]
fn path_calls_the_router_service() {
    let registry = registry();
    let routing = construct(
        &registry,
        RoutingExtension::CLASS,
        &php_array![0 => Value::Object(Arc::new(FakeRouter))],
    )
    .unwrap();
    let twig = twig(&registry, vec![routing]);
    let paths = twig
        .with_environment(|environment| {
            let extension = environment.extension(RoutingExtension::CLASS)?;
            let routing = extension
                .as_any()
                .and_then(|any| any.downcast_ref::<RoutingExtension>())
                .unwrap();
            let relative = routing.get_path(b"home", PhpArray::new(), true)?;
            let missing = routing
                .get_path(b"missing", PhpArray::new(), false)
                .map_err(|e| (e.class().to_owned(), e.message().to_vec()));
            Ok((relative, missing))
        })
        .unwrap();
    assert_eq!(
        (
            PhpString::from("/home#2"),
            Err((
                "Symfony\\Component\\Routing\\Exception\\RouteNotFoundException".to_owned(),
                b"Unable to generate a URL for the named route \"missing\" as such route does not exist.".to_vec()
            ))
        ),
        paths
    );
}

#[test]
fn the_extensions_refuse_arguments_of_other_types() {
    let registry = registry();
    let refused = [
        (ProfilerExtension::CLASS, php_array![0 => Value::Null]),
        (TranslationExtension::CLASS, php_array![0 => "translator"]),
        (HttpFoundationExtension::CLASS, php_array![0 => Value::Null]),
        (RoutingExtension::CLASS, PhpArray::new()),
    ]
    .map(|(class, arguments)| {
        construct(&registry, class, &arguments)
            .map_err(|e| e.to_string())
            .err()
    });
    assert_eq!(
        [
            Some("TypeError: Symfony\\Bridge\\Twig\\Extension\\ProfilerExtension::__construct(): Argument #1 ($profile) must be of type Twig\\Profiler\\Profile, null given".to_owned()),
            Some("TypeError: Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::__construct(): Argument #1 ($translator) must be of type ?Symfony\\Contracts\\Translation\\TranslatorInterface, string given".to_owned()),
            Some("TypeError: Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::__construct(): Argument #1 ($urlHelper) must be of type Symfony\\Component\\HttpFoundation\\UrlHelper, null given".to_owned()),
            Some("TypeError: Symfony\\Bridge\\Twig\\Extension\\RoutingExtension::__construct(): Argument #1 ($generator) must be of type Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface, null given".to_owned()),
        ],
        refused
    );
}

#[test]
fn the_app_variable_takes_the_request_stack_service() {
    let registry = registry();
    let app = construct(
        &registry,
        "Symfony\\Bridge\\Twig\\AppVariable",
        &PhpArray::new(),
    )
    .unwrap();
    let app = app.as_object().unwrap();
    app.call_method(
        "setRequestStack",
        &[RequestStackObject::value(RequestStack::default())],
    )
    .unwrap()
    .unwrap();
    let wrong = app
        .call_method("setRequestStack", &[Value::Null])
        .unwrap()
        .map_err(|thrown| thrown.message.to_string_lossy().into_owned());
    assert_eq!(
        Err("Symfony\\Bridge\\Twig\\AppVariable::setRequestStack(): Argument #1 ($requestStack) must be of type Symfony\\Component\\HttpFoundation\\RequestStack, null given".to_owned()),
        wrong
    );
}

#[test]
fn the_serializer_extension_and_runtime_have_constructors() {
    use symfony_serializer::Component;
    use symfony_serializer::component_object::ComponentObject;
    use symfony_serializer::encoder::JsonEncoder;
    use symfony_twig_bridge::extension::{SerializerExtension, SerializerRuntime};
    use symfony_twig_bridge::service::RuntimeObject;

    let registry = registry();
    let extension = construct(&registry, SerializerExtension::CLASS, &PhpArray::new()).unwrap();
    let twig = twig(&registry, vec![extension]);
    assert!(
        twig.with_environment(|environment| Ok(environment
            .extension(SerializerExtension::CLASS)
            .is_ok()))
            .unwrap()
    );

    let serializer = symfony_serializer::Serializer::new(
        Vec::new(),
        vec![Arc::new(JsonEncoder::default()) as Component],
        PhpArray::new(),
    )
    .unwrap();
    let runtime = construct(
        &registry,
        SerializerRuntime::CLASS,
        &php_array![0 => ComponentObject::value(serializer as Component)],
    )
    .unwrap();
    let runtime = RuntimeObject::of(&runtime).unwrap().runtime().unwrap();
    let runtime = runtime.downcast::<SerializerRuntime>().unwrap();
    assert_eq!(
        PhpString::from("[1,2]"),
        runtime
            .serialize(&Value::Array(php_array![1, 2]), "json", &PhpArray::new())
            .unwrap()
    );

    let refused = construct(
        &registry,
        SerializerRuntime::CLASS,
        &php_array![0 => Value::Null],
    )
    .map_err(|e| e.to_string())
    .err();
    assert_eq!(
        Some("TypeError: Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime::__construct(): Argument #1 ($serializer) must be of type Symfony\\Component\\Serializer\\SerializerInterface|Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface, null given".to_owned()),
        refused
    );
}

#[test]
fn the_template_listener_listens_to_the_template_attribute() {
    let registry = registry();
    let twig = Value::Object(twig(&registry, Vec::new()));
    let class = template_attribute_listener::CLASS;

    let listener = construct(&registry, class, &php_array![twig]).unwrap();

    assert_eq!(class, callable_of(&listener).unwrap().class());
    let error = construct(&registry, class, &php_array![1]).unwrap_err();
    assert_eq!(
        format!(
            "{class}::__construct(): Argument #1 ($twig) must be of type Twig\\Environment, int given"
        ),
        error.message()
    );
}

#[test]
fn the_container_makes_the_commands() {
    let registry = registry();
    let twig = Value::Object(twig(&registry, Vec::new()));
    let bundles = php_array!["AppBundle" => php_array!["path" => "/app", "namespace" => "App"]];
    let arguments = php_array![twig, "/project", bundles, "/project/templates", Value::Null];

    let command = construct(&registry, debug_command::CLASS, &arguments).unwrap();
    let mut tester = CommandTester::new(SharedCommand::from_value(&command).unwrap());
    let options = ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    };
    let status = tester
        .execute(php_array!["--filter" => "date"], options)
        .unwrap();
    assert_eq!(0, status);
    let display = tester.get_display(true).unwrap();
    assert!(display.contains(" * date_modify(modifier)\n"), "{display}");

    let arguments = php_array![
        arguments.get(&0.into()).unwrap().clone(),
        php_array!["*.twig"]
    ];
    let command = construct(&registry, lint_command::CLASS, &arguments).unwrap();
    let command = SharedCommand::from_value(&command).unwrap();
    assert_eq!(Some("lint:twig"), command.lock().get_name());
}

#[test]
fn the_emoji_and_workflow_extensions_are_added_to_the_environment() {
    let registry = registry();
    let workflows = Service::new(
        "Symfony\\Component\\Workflow\\Registry",
        Arc::new(Registry::new()),
    )
    .into_value();
    let workflow = construct(&registry, WorkflowExtension::CLASS, &php_array![workflows]).unwrap();
    let mut extensions = vec![workflow];
    if cfg!(feature = "emoji") {
        extensions.push(construct(&registry, EmojiExtension::CLASS, &PhpArray::new()).unwrap());
        assert!(registry.class("Transliterator").is_some());
    }
    let twig = twig(&registry, extensions);
    let found = twig
        .with_environment(|environment| {
            Ok([WorkflowExtension::CLASS, EmojiExtension::CLASS]
                .map(|class| environment.extension(class).is_ok()))
        })
        .unwrap();
    assert_eq!([true, cfg!(feature = "emoji")], found);

    let refused = construct(&registry, WorkflowExtension::CLASS, &php_array!["registry"]);
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}

#[test]
fn the_extractor_takes_the_environment() {
    let registry = registry();
    let class = "Symfony\\Bridge\\Twig\\Translation\\TwigExtractor";
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &PhpArray::new(),
    )
    .unwrap();
    let twig = construct(&registry, "Twig\\Environment", &php_array![loader]).unwrap();
    let extractor = construct(&registry, class, &php_array![twig]).unwrap();
    assert_eq!(extractor.debug_type(), class);
    let refused = construct(&registry, class, &php_array!["twig"]);
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}

#[cfg(feature = "validator")]
#[test]
fn the_twig_validator_takes_the_environment() {
    let registry = registry();
    let class = "Symfony\\Bridge\\Twig\\Validator\\Constraints\\TwigValidator";
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &PhpArray::new(),
    )
    .unwrap();
    let twig = construct(&registry, "Twig\\Environment", &php_array![loader]).unwrap();
    let validator = construct(&registry, class, &php_array![twig]).unwrap();
    assert!(
        symfony_validator::dependency_injection::ConstraintValidatorObject::of(&validator)
            .is_some()
    );
}

/// A mapping file names the constraint, as PHP's autoloader finds it.
#[cfg(feature = "validator")]
#[test]
fn the_constraint_of_a_template_is_known() {
    registry();
    assert!(
        symfony_validator::constraints::arguments::is_constraint_class(
            r"Symfony\Bridge\Twig\Validator\Constraints\Twig"
        )
    );
}
