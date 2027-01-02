//! Port of Symfony\Component\Routing\Tests\RouterTest.php. The PHPUnit
//! mocks of `LoaderInterface`, `UrlMatcherInterface` and
//! `RequestMatcherInterface` are structs that count their calls; the
//! matcher upstream sets through reflection is set with
//! [`Router::set_matcher`], and the generator's `defaultLocale` is read
//! with its accessor. With a cache directory the compiled routes are built
//! in memory (no PHP file is written; see `router.rs`), so
//! `testDefaultLocaleIsPassedToCompiledGeneratorCacheClass` checks the
//! same generator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Tests/RouterTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_routing::exception::Error;
use php2rs_rustfony_routing::request_context::{RequestContext, RunWith};
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use php2rs_rustfony_routing::router::{
    COMPILED_URL_GENERATOR, COMPILED_URL_MATCHER, Router, RouterMatcher, URL_GENERATOR,
};
use php2rs_rustfony_routing::url_generator::ReferenceType;
use rstest::rstest;
use symfony_config::definition::exception::{Class as ConfigClass, Error as ConfigError};
use symfony_config::loader::{LoaderInterface, LoaderResolverInterface};
use symfony_http_foundation::request::Request;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `$this->createMock(LoaderInterface::class)`: the `load()` calls, and
/// what `load()` returns.
#[derive(Debug, Default)]
struct Loader {
    calls: Mutex<Vec<(Value, Option<Vec<u8>>)>>,
    returns: Mutex<Option<Value>>,
}

impl Loader {
    /// `->method('load')->willReturn($value)`.
    fn will_return(value: Value) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            returns: Mutex::new(Some(value)),
        })
    }

    /// `->expects($this->once())->method('load')->with($resource, $type)`.
    fn verify_once(&self, resource: &str, r#type: Option<&str>) {
        let calls = self.calls.lock().unwrap();
        assert_eq!(1, calls.len(), "load() expected once");
        assert_eq!(Value::string(resource), calls[0].0);
        assert_eq!(r#type.map(|t| t.as_bytes().to_vec()), calls[0].1);
    }
}

impl LoaderInterface for Loader {
    fn class(&self) -> &'static str {
        "Mock_LoaderInterface"
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.calls
            .lock()
            .unwrap()
            .push((resource.clone(), r#type.map(<[u8]>::to_vec)));
        Ok(self.returns.lock().unwrap().clone().unwrap_or(Value::Null))
    }

    fn supports(&self, _: &Value, _: Option<&[u8]>) -> bool {
        false
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        Err(ConfigError::new(ConfigClass::Logic, "no resolver"))
    }

    fn set_resolver(&self, _: Arc<dyn LoaderResolverInterface>) {}
}

/// `getRouter($loader)`.
fn get_router(loader: Option<Arc<Loader>>) -> Result<Router, Error> {
    Router::new(
        loader.unwrap_or_default(),
        Value::string("routing.yml"),
        &PhpArray::new(),
        None,
        None,
        None,
    )
}

fn collection() -> Value {
    RouteCollectionObject::new(RouteCollection::new()).to_value()
}

fn expect_invalid_argument<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) {
    let e = result.unwrap_err();
    assert_eq!("InvalidArgumentException", e.class().name());
    assert!(
        e.message().as_bytes().starts_with(message.as_bytes()),
        "{:?}",
        e.message()
    );
}

#[test]
fn testSetOptionsWithSupportedOptions() -> TestResult {
    let mut router = get_router(None)?;
    router.set_options(&php_array![
        "cache_dir" => "./cache",
        "debug" => true,
        "resource_type" => "ResourceType",
    ])?;

    assert_eq!(&Value::string("./cache"), router.get_option(b"cache_dir")?);
    assert_eq!(&Value::Bool(true), router.get_option(b"debug")?);
    assert_eq!(
        &Value::string("ResourceType"),
        router.get_option(b"resource_type")?
    );
    Ok(())
}

#[test]
fn testSetOptionsWithUnsupportedOptions() -> TestResult {
    let mut router = get_router(None)?;
    expect_invalid_argument(
        router.set_options(&php_array![
            "cache_dir" => "./cache",
            "option_foo" => true,
            "option_bar" => "baz",
            "resource_type" => "ResourceType",
        ]),
        "The Router does not support the following options: \"option_foo\", \"option_bar\"",
    );
    Ok(())
}

#[test]
fn testSetOptionWithSupportedOption() -> TestResult {
    let mut router = get_router(None)?;
    router.set_option(b"cache_dir", Value::string("./cache"))?;

    assert_eq!(&Value::string("./cache"), router.get_option(b"cache_dir")?);
    Ok(())
}

#[test]
fn testSetOptionWithUnsupportedOption() -> TestResult {
    let mut router = get_router(None)?;
    expect_invalid_argument(
        router.set_option(b"option_foo", Value::Bool(true)),
        "The Router does not support the \"option_foo\" option",
    );
    Ok(())
}

#[test]
fn testGetOptionWithUnsupportedOption() -> TestResult {
    let router = get_router(None)?;
    expect_invalid_argument(
        router.get_option(b"option_foo"),
        "The Router does not support the \"option_foo\" option",
    );
    Ok(())
}

#[test]
fn testThatRouteCollectionIsLoaded() -> TestResult {
    let route_collection = collection();
    let loader = Loader::will_return(route_collection.clone());
    let mut router = get_router(Some(loader.clone()))?;
    router.set_option(b"resource_type", Value::string("ResourceType"))?;

    let returned = router.get_route_collection()?;
    loader.verify_once("routing.yml", Some("ResourceType"));
    assert!(Arc::ptr_eq(
        &RouteCollectionObject::of(&route_collection).unwrap(),
        &returned
    ));
    Ok(())
}

#[test]
fn testMatcherIsCreatedIfCacheIsNotConfigured() -> TestResult {
    let loader = Loader::will_return(collection());
    let mut router = get_router(Some(loader.clone()))?;
    router.set_option(b"cache_dir", Value::Null)?;

    // CompiledUrlMatcher extends UrlMatcher
    assert_eq!(COMPILED_URL_MATCHER, router.get_matcher()?.class());
    loader.verify_once("routing.yml", None);
    Ok(())
}

#[test]
fn testGeneratorIsCreatedIfCacheIsNotConfigured() -> TestResult {
    let loader = Loader::will_return(collection());
    let mut router = get_router(Some(loader.clone()))?;
    router.set_option(b"cache_dir", Value::Null)?;

    assert_eq!(COMPILED_URL_GENERATOR, router.get_generator()?.class());
    loader.verify_once("routing.yml", None);
    Ok(())
}

#[test]
fn testGeneratorIsCreatedIfCacheIsNotConfiguredNotCompiled() -> TestResult {
    let loader = Loader::will_return(collection());
    let mut router = get_router(Some(loader.clone()))?;
    router.set_option(b"cache_dir", Value::Null)?;
    router.set_option(b"generator_class", Value::string(URL_GENERATOR))?;

    assert_eq!(URL_GENERATOR, router.get_generator()?.class());
    assert_ne!(COMPILED_URL_GENERATOR, router.get_generator()?.class());
    loader.verify_once("routing.yml", None);
    Ok(())
}

/// `$this->createMock(UrlMatcherInterface::class)` or
/// `RequestMatcherInterface::class`: the calls of each method.
#[derive(Debug, Default)]
struct MatcherMock {
    request_matcher: bool,
    matches: Arc<AtomicUsize>,
    match_requests: Arc<AtomicUsize>,
}

impl RouterMatcher for MatcherMock {
    fn class(&self) -> &'static str {
        "Mock_UrlMatcherInterface"
    }

    fn match_path(&self, _: &[u8]) -> Option<Result<PhpArray, Error>> {
        if self.request_matcher {
            return None;
        }
        self.matches.fetch_add(1, Ordering::SeqCst);
        Some(Ok(PhpArray::new()))
    }

    fn match_request(&self, _: &mut Request) -> Option<Result<PhpArray, Error>> {
        if !self.request_matcher {
            return None;
        }
        self.match_requests.fetch_add(1, Ordering::SeqCst);
        Some(Ok(PhpArray::new()))
    }

    fn set_context(&mut self, _: RequestContext) {}
}

fn request() -> Result<Request, Box<dyn std::error::Error>> {
    Ok(Request::create("/")?)
}

#[test]
fn testMatchRequestWithUrlMatcherInterface() -> TestResult {
    let matcher = MatcherMock::default();
    let match_calls = matcher.matches.clone();

    let mut router = get_router(None)?;
    router.set_matcher(Box::new(matcher));

    router.match_request(&mut request()?)?;
    assert_eq!(1, match_calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testMatchRequestWithRequestMatcherInterface() -> TestResult {
    let matcher = MatcherMock {
        request_matcher: true,
        ..MatcherMock::default()
    };
    let match_requests = matcher.match_requests.clone();

    let mut router = get_router(None)?;
    router.set_matcher(Box::new(matcher));

    router.match_request(&mut request()?)?;
    assert_eq!(1, match_requests.load(Ordering::SeqCst));
    Ok(())
}

/// `new Router($loader, 'routing.yml', ['cache_dir' => $cacheDir], null,
/// null, 'hr')`, then `getGenerator()`'s `defaultLocale`.
fn default_locale_of_generator(
    cache_dir: Value,
) -> Result<Option<PhpString>, Box<dyn std::error::Error>> {
    let loader = Loader::will_return(collection());
    let mut router = Router::new(
        loader.clone(),
        Value::string("routing.yml"),
        &php_array!["cache_dir" => cache_dir],
        None,
        None,
        Some(PhpString::from("hr")),
    )?;

    let generator = router.get_generator()?;
    let locale = generator.default_locale().cloned();
    loader.verify_once("routing.yml", None);
    Ok(locale)
}

#[test]
fn testDefaultLocaleIsPassedToGeneratorClass() -> TestResult {
    assert_eq!(
        Some(PhpString::from("hr")),
        default_locale_of_generator(Value::Null)?
    );
    Ok(())
}

#[test]
fn testDefaultLocaleIsPassedToCompiledGeneratorCacheClass() -> TestResult {
    let cache_dir = std::env::temp_dir().join("sf_router_test");
    let cache_dir = Value::string(cache_dir.to_string_lossy().into_owned());
    assert_eq!(
        Some(PhpString::from("hr")),
        default_locale_of_generator(cache_dir)?
    );
    Ok(())
}

#[test]
fn testGenerateWithinRunWithUsesTheGivenContext() -> TestResult {
    let mut collection = RouteCollection::new();
    collection.add("home", Route::new("/home")?, 0);

    let mut router = Router::new(
        Loader::will_return(RouteCollectionObject::new(collection).to_value()),
        Value::string("routing.yml"),
        &PhpArray::new(),
        Some(RequestContext::new(
            "",
            "GET",
            "localhost",
            "http",
            80,
            443,
            "/",
            "",
            None,
        )),
        None,
        None,
    )?;
    let home =
        |router: &mut Router| router.generate(b"home", PhpArray::new(), ReferenceType::AbsoluteUrl);

    assert_eq!(PhpString::from("http://localhost/home"), home(&mut router)?);

    let url = router.run_with(
        home,
        &RunWith {
            host: Some("acme.example.com"),
            scheme: Some("https"),
            ..RunWith::default()
        },
    )?;

    assert_eq!(PhpString::from("https://acme.example.com/home"), url);
    assert_eq!(PhpString::from("http://localhost/home"), home(&mut router)?);
    Ok(())
}

#[rstest]
#[case::target("article")]
#[case::alias("old_article")]
fn testGenerateUrlAfterRemovingTargetOfChainedAliases(#[case] name: &str) -> TestResult {
    let mut routes = RouteCollection::new();
    routes.add("article", Route::new("/article")?, 0);
    routes.add("home", Route::new("/home")?, 0);
    routes.add_alias(b"legacy_article", b"old_article")?;
    routes.add_alias(b"old_article", b"article")?;
    let homepage = routes.add_alias(b"homepage", b"home")?.clone();

    routes.remove(name.as_bytes());

    let aliases = routes.aliases();
    assert_eq!(vec![(&PhpString::from("homepage"), &homepage)], aliases);

    let loader = Loader::will_return(RouteCollectionObject::new(routes).to_value());
    let url = get_router(Some(loader))?.generate(
        b"home",
        PhpArray::new(),
        ReferenceType::AbsolutePath,
    )?;
    assert_eq!("/home", url.to_string_lossy());
    Ok(())
}
