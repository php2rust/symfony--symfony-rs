//! Port of Symfony\Component\Routing\Tests\DependencyInjection\RouterTest.php.
//! Names and assertions are PHPUnit's. The loader stub is a Rust
//! `LoaderInterface` that returns the routes, set in a `DependencyInjection`
//! `Container` as `routing.loader`; `getParameterBag()` is a
//! `ContainerBag`. An exception is the router's error: its class and
//! message.
//!
//! `testCacheValidityWithContainerParameters` is not ported: it reads the
//! `url_matching_routes.php` cache file and its meta file, which the
//! routing crate does not write (the compiled routes are built in memory).
//!
//! Upstream: symfony/routing Tests/DependencyInjection/RouterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_routing::dependency_injection::router::{Router, RouterContainer};
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use php2rs_rustfony_routing::router::RouterError;
use php2rs_rustfony_routing::url_generator::ReferenceType;
use symfony_config::loader::{LoaderInterface, LoaderObject, LoaderResolverInterface};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::ParameterBag;
use symfony_dependency_injection::config::ContainerParametersResource;
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::parameter_bag::ContainerBag;

const DI_RUNTIME_EXCEPTION: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException";

/// `$this->createStub(LoaderInterface::class)` whose `load()` returns the
/// routes.
#[derive(Debug)]
struct StubLoader(Arc<RouteCollectionObject>);

impl LoaderInterface for StubLoader {
    fn class(&self) -> &'static str {
        "Mock_LoaderInterface"
    }

    fn load(&self, _: &Value, _: Option<&[u8]>) -> Result<Value, ConfigError> {
        Ok(self.0.to_value())
    }

    fn supports(&self, _: &Value, _: Option<&[u8]>) -> bool {
        false
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        Err(ConfigError::new(ConfigClass::Logic, "no resolver"))
    }

    fn set_resolver(&self, _: Arc<dyn LoaderResolverInterface>) {}
}

/// A PSR-11 container stub (`createStub(ContainerInterface::class)`).
struct PsrStub;

impl psr_container::ContainerInterface for PsrStub {
    fn get(&self, _: &[u8]) -> Result<Value, psr_container::Throwable> {
        Ok(Value::Null)
    }

    fn has(&self, _: &[u8]) -> bool {
        false
    }
}

/// `getServiceContainer($routes)`, and `getPsr11ServiceContainer()`,
/// which builds the same `Container`.
fn get_service_container(routes: RouteCollection) -> TestResult<Arc<Container>> {
    let sc = Container::new(None);
    let loader: Arc<dyn LoaderInterface> = Arc::new(StubLoader(RouteCollectionObject::new(routes)));
    ContainerInterface::set(&*sc, "routing.loader", Some(LoaderObject::value(loader)))?;
    Ok(sc)
}

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn sf(sc: &Arc<Container>) -> RouterContainer {
    RouterContainer::Symfony(sc.clone())
}

/// `getParameterBag($params)`.
fn get_parameter_bag(params: &PhpArray) -> TestResult<Arc<dyn psr_container::ContainerInterface>> {
    Ok(Arc::new(ContainerBag::new(Container::new(Some(
        ParameterBag::new(params)?,
    )))))
}

/// `new Router($container, $resource, [], null, $parameters)`.
fn router(
    container: RouterContainer,
    parameters: Option<Arc<dyn psr_container::ContainerInterface>>,
) -> Result<Router, RouterError> {
    Router::new(
        container,
        Value::from("foo"),
        &PhpArray::new(),
        None,
        parameters,
        None,
        None,
    )
}

fn route(path: &str, arguments: Arguments) -> TestResult<Route> {
    Ok(Route::with(path, arguments)?)
}

fn routes_with(name: &str, route: Route) -> RouteCollection {
    let mut routes = RouteCollection::new();
    routes.add(name, route, 0);
    routes
}

/// `$router->getRouteCollection()->get($name)`.
fn get(router: &mut Router, name: &str) -> TestResult<Route> {
    let collection = router.get_route_collection()?;
    let collection = collection.lock();
    Ok(collection
        .get(name.as_bytes())?
        .cloned()
        .ok_or("no such route")?)
}

fn assert_error(result: Result<impl std::fmt::Debug, RouterError>, class: &str, message: &str) {
    let Err(error) = result else {
        panic!("no exception");
    };
    assert_eq!(class, error.class());
    assert_eq!(message, String::from_utf8_lossy(error.message()));
}

/// A PHP string as text.
fn text(s: &PhpString) -> String {
    String::from_utf8_lossy(s.as_bytes()).into_owned()
}

fn generate(router: &mut Router, name: &str, parameters: PhpArray) -> TestResult<PhpString> {
    Ok(router.generate(name.as_bytes(), parameters, ReferenceType::AbsolutePath)?)
}

#[test]
fn testConstructThrowsOnNonSymfonyNorPsr11Container() {
    assert_error(
        Router::new(
            RouterContainer::Psr(Arc::new(PsrStub)),
            Value::from("foo"),
            &PhpArray::new(),
            None,
            None,
            None,
            None,
        ),
        "LogicException",
        "You should either pass a \"Symfony\\Component\\DependencyInjection\\ContainerInterface\" instance or provide the $parameters argument of the \"Symfony\\Component\\Routing\\DependencyInjection\\Router::__construct\" method.",
    );
}

fn locale_routes() -> TestResult<RouteCollection> {
    Ok(routes_with(
        "foo",
        route(
            " /{_locale}",
            Arguments {
                defaults: php_array!["_locale" => "%locale%"],
                requirements: php_array!["_locale" => "en|es"],
                condition: "\"%foo%\" == \"bar\"".into(),
                ..Arguments::default()
            },
        )?,
    ))
}

#[test]
fn testGenerateWithServiceParam() -> TestResult {
    let sc = get_service_container(locale_routes()?)?;
    let parameters = get_parameter_bag(&php_array!["locale" => "es", "foo" => "bar"])?;

    let mut router = router(sf(&sc), Some(parameters))?;

    assert_eq!(
        "/en",
        text(&generate(
            &mut router,
            "foo",
            php_array!["_locale" => "en"]
        )?)
    );
    assert_eq!(
        "/",
        text(&generate(
            &mut router,
            "foo",
            php_array!["_locale" => "es"]
        )?)
    );
    assert_eq!(
        "\"bar\" == \"bar\"",
        text(get(&mut router, "foo")?.condition())
    );
    Ok(())
}

#[test]
fn testGenerateWithServiceParamWithSfContainer() -> TestResult {
    let sc = get_service_container(locale_routes()?)?;
    sc.set_parameter("locale", Value::from("es"))?;
    sc.set_parameter("foo", Value::from("bar"))?;

    let mut router = router(sf(&sc), None)?;

    assert_eq!(
        "/en",
        text(&generate(
            &mut router,
            "foo",
            php_array!["_locale" => "en"]
        )?)
    );
    assert_eq!(
        "/",
        text(&generate(
            &mut router,
            "foo",
            php_array!["_locale" => "es"]
        )?)
    );
    assert_eq!(
        "\"bar\" == \"bar\"",
        text(get(&mut router, "foo")?.condition())
    );
    Ok(())
}

#[test]
fn testGenerateWithDefaultLocale() -> TestResult {
    let mut collection = RouteCollection::new();
    let route = Route::new("")?;
    let name = "testFoo";
    for (locale, path) in [("hr", "/test-hr"), ("en", "/test-en")] {
        let mut localized_route = route.clone();
        localized_route.set_default(b"_locale", Value::from(locale))?;
        localized_route.set_default(b"_canonical_route", Value::from(name))?;
        localized_route.set_path(path)?;
        collection.add(format!("{name}.{locale}"), localized_route, 0);
    }

    let sc = get_service_container(collection)?;

    let mut router = Router::new(
        sf(&sc),
        Value::from(""),
        &PhpArray::new(),
        None,
        None,
        None,
        Some(PhpString::from("hr")),
    )?;

    assert_eq!(
        "/test-hr",
        text(&generate(&mut router, name, PhpArray::new())?)
    );

    assert_eq!(
        "/test-en",
        text(&generate(&mut router, name, php_array!["_locale" => "en"])?)
    );
    assert_eq!(
        "/test-hr",
        text(&generate(&mut router, name, php_array!["_locale" => "hr"])?)
    );
    Ok(())
}

fn defaults_routes() -> TestResult<RouteCollection> {
    Ok(routes_with(
        "foo",
        route(
            "/foo",
            Arguments {
                defaults: php_array![
                    "foo" => "before_%parameter.foo%",
                    "bar" => "%parameter.bar%_after",
                    "baz" => "%%escaped%%",
                    "boo" => php_array!["%parameter%", "%%escaped_parameter%%", php_array!["%bee_parameter%", "bee"]],
                    "bee" => php_array!["bee", "bee"],
                ],
                ..Arguments::default()
            },
        )?,
    ))
}

fn expected_defaults() -> PhpArray {
    php_array![
        "foo" => "before_foo",
        "bar" => "bar_after",
        "baz" => "%escaped%",
        "boo" => php_array!["boo", "%escaped_parameter%", php_array!["foo_bee", "bee"]],
        "bee" => php_array!["bee", "bee"],
    ]
}

#[test]
fn testDefaultsPlaceholders() -> TestResult {
    let sc = get_service_container(defaults_routes()?)?;
    let parameters = get_parameter_bag(&php_array![
        "parameter.foo" => "foo",
        "parameter.bar" => "bar",
        "parameter" => "boo",
        "bee_parameter" => "foo_bee",
    ])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!(&expected_defaults(), route.defaults());
    Ok(())
}

#[test]
fn testDefaultsPlaceholdersWithSfContainer() -> TestResult {
    let sc = get_service_container(defaults_routes()?)?;
    sc.set_parameter("parameter.foo", Value::from("foo"))?;
    sc.set_parameter("parameter.bar", Value::from("bar"))?;
    sc.set_parameter("parameter", Value::from("boo"))?;
    sc.set_parameter("bee_parameter", Value::from("foo_bee"))?;

    let mut router = router(sf(&sc), None)?;
    let route = get(&mut router, "foo")?;

    assert_eq!(&expected_defaults(), route.defaults());
    Ok(())
}

fn requirements_routes() -> TestResult<RouteCollection> {
    Ok(routes_with(
        "foo",
        route(
            "/foo",
            Arguments {
                requirements: php_array![
                    "foo" => "before_%parameter.foo%",
                    "bar" => "%parameter.bar%_after",
                    "baz" => "%%escaped%%",
                ],
                ..Arguments::default()
            },
        )?,
    ))
}

fn expected_requirements() -> PhpArray {
    php_array!["foo" => "before_foo", "bar" => "bar_after", "baz" => "%escaped%"]
}

#[test]
fn testRequirementsPlaceholders() -> TestResult {
    let sc = get_service_container(requirements_routes()?)?;
    let parameters =
        get_parameter_bag(&php_array!["parameter.foo" => "foo", "parameter.bar" => "bar"])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!(&expected_requirements(), route.requirements());
    Ok(())
}

#[test]
fn testRequirementsPlaceholdersWithSfContainer() -> TestResult {
    let sc = get_service_container(requirements_routes()?)?;
    sc.set_parameter("parameter.foo", Value::from("foo"))?;
    sc.set_parameter("parameter.bar", Value::from("bar"))?;

    let mut router = router(sf(&sc), None)?;
    let route = get(&mut router, "foo")?;

    assert_eq!(&expected_requirements(), route.requirements());
    Ok(())
}

#[test]
fn testPatternPlaceholders() -> TestResult {
    let collection = routes_with(
        "foo",
        Route::new("/before/%parameter.foo%/after/%%escaped%%")?,
    );
    let sc = get_service_container(collection)?;
    let parameters = get_parameter_bag(&php_array!["parameter.foo" => "foo"])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!("/before/foo/after/%escaped%", text(route.path()));
    Ok(())
}

#[test]
fn testPatternPlaceholdersWithSfContainer() -> TestResult {
    let collection = routes_with(
        "foo",
        Route::new("/before/%parameter.foo%/after/%%escaped%%")?,
    );
    let sc = get_service_container(collection)?;
    sc.set_parameter("parameter.foo", Value::from("foo-%%escaped%%"))?;

    let mut router = router(sf(&sc), None)?;
    let route = get(&mut router, "foo")?;

    assert_eq!("/before/foo-%escaped%/after/%escaped%", text(route.path()));
    Ok(())
}

#[test]
fn testEnvPlaceholders() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%env(FOO)%")?))?;

    let mut router = router(sf(&sc), Some(get_parameter_bag(&PhpArray::new())?))?;

    assert_error(
        router.get_route_collection(),
        DI_RUNTIME_EXCEPTION,
        "Using \"%env(FOO)%\" is not allowed in routing configuration.",
    );
    Ok(())
}

#[test]
fn testEnvPlaceholdersWithSfContainer() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%env(FOO)%")?))?;

    let mut router = router(sf(&sc), None)?;

    assert_error(
        router.get_route_collection(),
        DI_RUNTIME_EXCEPTION,
        "Using \"%env(FOO)%\" is not allowed in routing configuration.",
    );
    Ok(())
}

#[test]
fn testIndirectEnvPlaceholders() -> TestResult {
    let container = get_service_container(routes_with("foo", Route::new("/%foo%")?))?;
    let mut router = router(sf(&container), None)?;
    container.set_parameter("foo", Value::from("foo-%bar%"))?;
    container.set_parameter("bar", Value::from("%env(string:FOO)%"))?;

    assert_error(
        router.get_route_collection(),
        DI_RUNTIME_EXCEPTION,
        "Using \"%env(string:FOO)%\" is not allowed in routing configuration.",
    );
    Ok(())
}

#[test]
fn testEnvPlaceholderInResolvedValue() -> TestResult {
    let mut route = Route::new("foo")?;
    route.set_host("%route.host%")?;
    let container = get_service_container(routes_with("foo", route))?;
    let mut router = router(sf(&container), None)?;
    container.set_parameter(
        "route.host",
        Value::from("env_abcdef1234567890_APP_HOST_abcdef1234567890abcdef1234567890"),
    )?;

    assert_error(
        router.get_route_collection(),
        DI_RUNTIME_EXCEPTION,
        "The container parameter \"route.host\" resolves to an env var, which is not allowed in routing configuration.",
    );
    Ok(())
}

fn host_routes() -> TestResult<RouteCollection> {
    let mut route = Route::new("foo")?;
    route.set_host("/before/%parameter.foo%/after/%%escaped%%")?;
    Ok(routes_with("foo", route))
}

#[test]
fn testHostPlaceholders() -> TestResult {
    let sc = get_service_container(host_routes()?)?;
    let parameters = get_parameter_bag(&php_array!["parameter.foo" => "foo"])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!("/before/foo/after/%escaped%", text(route.host()));
    Ok(())
}

#[test]
fn testHostPlaceholdersWithSfContainer() -> TestResult {
    let sc = get_service_container(host_routes()?)?;
    sc.set_parameter("parameter.foo", Value::from("foo"))?;

    let mut router = router(sf(&sc), None)?;
    let route = get(&mut router, "foo")?;

    assert_eq!("/before/foo/after/%escaped%", text(route.host()));
    Ok(())
}

#[test]
fn testExceptionOnNonExistentParameterWithSfContainer() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%nope%")?))?;

    let mut router = router(sf(&sc), None)?;

    assert_error(
        router.get_route_collection(),
        "Symfony\\Component\\DependencyInjection\\Exception\\ParameterNotFoundException",
        "You have requested a non-existent parameter \"nope\".",
    );
    Ok(())
}

#[test]
fn testExceptionOnNonExistentParameterIsThrownOnEveryCall() -> TestResult {
    let mut route = Route::new("/foo")?;
    route.set_host("%app.host%")?;
    let sc = get_service_container(routes_with("foo", route))?;

    let mut router = router(sf(&sc), None)?;

    for _ in 0..2 {
        assert_error(
            router.get_route_collection(),
            "Symfony\\Component\\DependencyInjection\\Exception\\ParameterNotFoundException",
            "You have requested a non-existent parameter \"app.host\".",
        );
    }
    Ok(())
}

fn object_parameters() -> TestResult<Arc<dyn psr_container::ContainerInterface>> {
    let pc = Container::new(None);
    ContainerInterface::set(&*pc, "object", Some(StdClass::object(PhpArray::new())))?;
    Ok(pc)
}

#[test]
fn testExceptionOnNonStringParameter() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%object%")?))?;

    let mut router = router(sf(&sc), Some(object_parameters()?))?;

    assert_error(
        router.get_route_collection(),
        DI_RUNTIME_EXCEPTION,
        "The container parameter \"object\", used in the route configuration value \"/%object%\", must be a string or numeric, but it is of type \"stdClass\".",
    );
    Ok(())
}

#[test]
fn testExceptionOnNonStringParameterWithSfContainer() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%object%")?))?;

    let mut router = router(sf(&sc), Some(object_parameters()?))?;

    assert_error(
        router.get_route_collection(),
        DI_RUNTIME_EXCEPTION,
        "The container parameter \"object\", used in the route configuration value \"/%object%\", must be a string or numeric, but it is of type \"stdClass\".",
    );
    Ok(())
}

/// `getNonStringValues()`.
fn get_non_string_values() -> Vec<Value> {
    vec![
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        StdClass::object(PhpArray::new()),
        Value::Array(php_array!["foo", "bar"]),
        Value::Array(php_array![PhpArray::new()]),
    ]
}

fn non_string_routes(value: &Value) -> TestResult<RouteCollection> {
    Ok(routes_with(
        "foo",
        route(
            "foo",
            Arguments {
                defaults: php_array!["foo" => value.clone()],
                requirements: php_array!["foo" => "\\d+"],
                ..Arguments::default()
            },
        )?,
    ))
}

#[test]
fn testDefaultValuesAsNonStrings() -> TestResult {
    for value in get_non_string_values() {
        let sc = get_service_container(non_string_routes(&value)?)?;

        let mut router = router(sf(&sc), Some(get_parameter_bag(&PhpArray::new())?))?;
        let route = get(&mut router, "foo")?;

        let default = route.default_value(b"foo").cloned().unwrap_or_default();
        assert!(value.identical(&default), "{value:?}");
    }
    Ok(())
}

#[test]
fn testDefaultValuesAsNonStringsWithSfContainer() -> TestResult {
    for value in get_non_string_values() {
        let sc = get_service_container(non_string_routes(&value)?)?;

        let mut router = router(sf(&sc), None)?;
        let route = get(&mut router, "foo")?;

        let default = route.default_value(b"foo").cloned().unwrap_or_default();
        assert!(value.identical(&default), "{value:?}");
    }
    Ok(())
}

/// `$routeCollection->getResources()` as their strings.
fn resource_strings(router: &mut Router) -> TestResult<Vec<Vec<u8>>> {
    let collection = router.get_route_collection()?;
    let collection = collection.lock();
    Ok(collection
        .resources()
        .iter()
        .map(|r| r.to_string())
        .collect())
}

#[test]
fn testGetRouteCollectionAddsContainerParametersResource() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%locale%")?))?;
    let parameters = get_parameter_bag(&php_array!["locale" => "en"])?;

    let mut router = router(sf(&sc), Some(parameters))?;

    let expected = ContainerParametersResource::new(php_array!["locale" => "en"]);
    assert_eq!(
        vec![symfony_config::resource::ResourceInterface::to_string(
            &expected
        )],
        resource_strings(&mut router)?
    );
    Ok(())
}

#[test]
fn testGetRouteCollectionAddsContainerParametersResourceWithSfContainer() -> TestResult {
    let sc = get_service_container(routes_with("foo", Route::new("/%locale%")?))?;
    sc.set_parameter("locale", Value::from("en"))?;

    let mut router = router(sf(&sc), None)?;

    let expected = ContainerParametersResource::new(php_array!["locale" => "en"]);
    assert_eq!(
        vec![symfony_config::resource::ResourceInterface::to_string(
            &expected
        )],
        resource_strings(&mut router)?
    );
    Ok(())
}

#[test]
fn testBooleanContainerParametersWithinRouteCondition() -> TestResult {
    let mut route = Route::new("foo")?;
    route.set_condition("%parameter.true% or %parameter.false%");
    let sc = get_service_container(routes_with("foo", route))?;
    let parameters =
        get_parameter_bag(&php_array!["parameter.true" => true, "parameter.false" => false])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!("1 or 0", text(route.condition()));
    Ok(())
}

#[test]
fn testResolvingSchemes() -> TestResult {
    let route = route(
        "/test",
        Arguments {
            schemes: vec!["%parameter.http%".into(), "%parameter.https%".into()],
            ..Arguments::default()
        },
    )?;
    let sc = get_service_container(routes_with("foo", route))?;
    let parameters = get_parameter_bag(&php_array![
        "parameter.http" => "http",
        "parameter.https" => "https",
    ])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!(&php_array!["http", "https"], route.schemes());
    Ok(())
}

#[test]
fn testResolvingMethods() -> TestResult {
    let route = route(
        "/test",
        Arguments {
            methods: vec!["%parameter.get%".into(), "%parameter.post%".into()],
            ..Arguments::default()
        },
    )?;
    let sc = get_service_container(routes_with("foo", route))?;
    let parameters = get_parameter_bag(&php_array![
        "PARAMETER.GET" => "GET",
        "PARAMETER.POST" => "POST",
    ])?;

    let mut router = router(sf(&sc), Some(parameters))?;
    let route = get(&mut router, "foo")?;

    assert_eq!(&php_array!["GET", "POST"], route.methods());
    Ok(())
}

/// `new Route($path, ['_template' => 'pages/faq.html.twig', ...])`.
fn template_routes(defaults: PhpArray) -> TestResult<RouteCollection> {
    let arguments = Arguments {
        defaults,
        ..Arguments::default()
    };
    Ok(routes_with("faq", route("/faq.html", arguments)?))
}

#[test]
fn testTemplateWithoutControllerThrowsOnEachLoad() -> TestResult {
    let routes = template_routes(php_array!["_template" => "pages/faq.html.twig"])?;
    let mut kernel_router = router(sf(&get_service_container(routes)?), None)?;

    for _ in 0..2 {
        assert_error(
            kernel_router.get_route_collection(),
            "Symfony\\Component\\Routing\\Exception\\LogicException",
            "The \"faq\" route has a template but no controller to render it.",
        );
    }
    Ok(())
}

#[test]
fn testTemplateWithControllerIsKept() -> TestResult {
    let routes = template_routes(php_array![
        "_controller" => "App\\FaqController",
        "_template" => "pages/faq.html.twig",
    ])?;
    let mut kernel_router = router(sf(&get_service_container(routes)?), None)?;

    assert_eq!(
        Some(&Value::from("pages/faq.html.twig")),
        get(&mut kernel_router, "faq")?.default_value(b"_template")
    );
    Ok(())
}
