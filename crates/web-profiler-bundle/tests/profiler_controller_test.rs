//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Controller\ProfilerControllerTest.php:
//! the tests that build the controller with stubs and mocks. Those that
//! run `WebProfilerBundleKernel` are not ported yet.
//!
//! The mocked `Profiler` and Twig `Environment` are [`ProfilerMock`] and
//! [`TwigMock`]; `openAction()` reads upstream's bundle directory, and the
//! test is skipped when upstream is not fetched.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Controller/ProfilerControllerTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Handle, PhpArray, PhpString, Thrown, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollectorInterface, DumpDataCollector, ExceptionDataCollector, RequestDataCollector,
};
use symfony_http_kernel::exception::{HttpClass, HttpException, Throwable};
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::{Find, Profile, ProfileRef};
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_twig_bridge::event_listener::TemplateRenderer;
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_web_profiler_bundle::controller::ProfilerController;
use symfony_web_profiler_bundle::controller::profiler_controller::ProfilerService;
use symfony_web_profiler_bundle::csp::content_security_policy_handler::ContentSecurityPolicyHandler;
use symfony_web_profiler_bundle::csp::nonce_generator::NonceGeneratorInterface;
use symfony_web_profiler_bundle::profiler::template_manager::{ProfilerCollectors, TemplateExists};

/// `$this->createStub(UrlGeneratorInterface::class)`: `generate()` gives
/// `''`.
#[derive(Default)]
struct UrlGeneratorStub {
    context: RequestContext,
}

impl UrlGeneratorInterface for UrlGeneratorStub {
    fn generate(
        &self,
        _name: &[u8],
        _parameters: PhpArray,
        _reference_type: ReferenceType,
    ) -> Result<PhpString, symfony_routing::exception::Error> {
        Ok(PhpString::default())
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

/// How the profiler mock answers `loadProfile()`.
type LoadProfileFn = Box<dyn Fn(&str) -> Option<ProfileRef> + Send + Sync>;

/// The stubbed or mocked `Profiler`: `loadProfile()` and `find()` answer
/// as the test sets them, and their calls are counted; `has()` is true
/// for the names the test gives.
#[derive(Default)]
struct ProfilerMock {
    load_profile: Option<LoadProfileFn>,
    load_profile_calls: AtomicUsize,
    find: Vec<PhpArray>,
    find_calls: AtomicUsize,
    has: Vec<String>,
    has_calls: AtomicUsize,
}

impl ProfilerCollectors for ProfilerMock {
    fn has(&self, name: &str) -> bool {
        self.has_calls.fetch_add(1, Ordering::SeqCst);
        self.has.iter().any(|n| n == name)
    }
}

impl ProfilerService for ProfilerMock {
    fn disable(&self) {}

    fn find(
        &self,
        _criteria: &Find<'_>,
        _start: Option<&str>,
        _end: Option<&str>,
    ) -> Result<Vec<PhpArray>, Throwable> {
        self.find_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.find.clone())
    }

    fn load_profile(&self, token: &str) -> Result<Option<ProfileRef>, Throwable> {
        self.load_profile_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.load_profile.as_ref().and_then(|f| f(token)))
    }
}

/// The stubbed or mocked Twig `Environment`: `render()` gives `''` and
/// records its calls; the loader's `exists()` is true for the templates
/// the test gives, and its calls are counted.
#[derive(Default)]
struct TwigMock {
    renders: Mutex<Vec<(String, PhpArray)>>,
    exists: Vec<String>,
    exists_calls: AtomicUsize,
}

impl TwigMock {
    fn renders(&self) -> Vec<(String, PhpArray)> {
        self.renders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl TemplateRenderer for TwigMock {
    fn render(&self, name: &str, context: PhpArray) -> Result<Vec<u8>, twig::Error> {
        self.renders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((name.to_owned(), context));
        Ok(Vec::new())
    }

    fn render_block(
        &self,
        _name: &str,
        _block: &str,
        _context: PhpArray,
    ) -> Result<Vec<u8>, twig::Error> {
        Ok(Vec::new())
    }
}

impl TemplateExists for TwigMock {
    fn exists(&self, name: &str) -> Result<bool, twig::Error> {
        self.exists_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.exists.iter().any(|n| n == name))
    }
}

/// `$nonceGenerator->method('generate')->willReturn('dummy_nonce')`.
struct DummyNonceGenerator;

impl NonceGeneratorInterface for DummyNonceGenerator {
    fn generate(&self) -> Result<String, Thrown> {
        Ok("dummy_nonce".to_owned())
    }
}

fn url_generator() -> Arc<dyn UrlGeneratorInterface + Send + Sync> {
    Arc::new(UrlGeneratorStub::default())
}

/// `new ProfilerController($urlGenerator, null, new Environment(new
/// ArrayLoader()), [])`.
fn controller_without_profiler() -> ProfilerController {
    ProfilerController::new(
        url_generator(),
        None,
        Arc::new(TwigMock::default()),
        PhpArray::new(),
        None,
        None,
    )
}

/// `createController($profiler, $twig, $withCSP, $templates)`.
fn create_controller(
    profiler: Arc<ProfilerMock>,
    twig: Arc<TwigMock>,
    with_csp: bool,
    templates: PhpArray,
) -> ProfilerController {
    let csp_handler = with_csp.then(|| {
        Arc::new(ContentSecurityPolicyHandler::new(Arc::new(DummyNonceGenerator)))
            as Arc<dyn symfony_web_profiler_bundle::csp::content_security_policy_handler::CspHandlerInterface>
    });
    ProfilerController::new(
        url_generator(),
        Some(profiler),
        twig,
        templates,
        csp_handler,
        None,
    )
}

fn request(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// `expectException(NotFoundHttpException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_not_found(result: Result<Response, Throwable>, message: &str) {
    let error = result.unwrap_err();
    assert!(
        error
            .downcast_ref::<HttpException>()
            .is_some_and(|e| e.class() == HttpClass::NotFound),
        "{error}"
    );
    assert_eq!(message, error.to_string());
}

const PROFILER_DISABLED: &str = "The profiler must be enabled.";

#[test]
fn testHomeActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().home_action(),
        PROFILER_DISABLED,
    );
}

#[test]
fn testToolbarActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().toolbar_action(&request("/_wdt/foo-token"), None),
        PROFILER_DISABLED,
    );
}

#[rstest]
#[case::data_set_0(None)]
#[case::data_set_1(Some("empty"))]
fn testToolbarActionWithEmptyToken(#[case] token: Option<&str>) {
    let controller = create_controller(
        Arc::new(ProfilerMock::default()),
        Arc::new(TwigMock::default()),
        false,
        PhpArray::new(),
    );

    let response = controller
        .toolbar_action(&request("/_wdt/empty"), token)
        .unwrap();
    assert_eq!(200, response.get_status_code());
}

#[test]
fn testToolbarStylesheetActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().toolbar_stylesheet_action(),
        PROFILER_DISABLED,
    );
}

/// The bundle's directory in upstream, or `None` when upstream is not
/// fetched.
fn bundle_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/web-profiler-bundle");
    if dir.join("Controller/ProfilerController.php").is_file() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/symfony/web-profiler-bundle is not fetched");
        None
    }
}

#[rstest]
#[case::data_set_0("README.md", true)]
#[case::data_set_1("composer.json", true)]
#[case::data_set_2("Controller/ProfilerController.php", true)]
#[case::data_set_3(".gitignore", false)]
#[case::data_set_4("../TwigBundle/README.md", false)]
#[case::data_set_5("Controller/../README.md", false)]
#[case::data_set_6("Controller/./ProfilerController.php", false)]
fn testOpeningDisallowedPaths(#[case] path: &str, #[case] is_allowed: bool) {
    let Some(base_dir) = bundle_dir() else {
        return;
    };
    let controller = ProfilerController::new(
        url_generator(),
        Some(Arc::new(ProfilerMock::default())),
        Arc::new(TwigMock::default()),
        PhpArray::new(),
        None,
        Some(base_dir.to_string_lossy().into_owned()),
    );

    let request = Request::create_with(
        "/_wdt/open",
        Create {
            parameters: php_array!["file" => path],
            ..Create::default()
        },
    )
    .unwrap();
    match controller.open_action(&Handle::new(request)) {
        Ok(response) => {
            assert_eq!(200, response.get_status_code());
            assert!(is_allowed);
        }
        Err(error) => {
            assert!(error.downcast_ref::<HttpException>().is_some());
            assert!(!is_allowed);
        }
    }
}

#[rstest]
#[case::data_set_0(true)]
#[case::data_set_1(false)]
fn testReturns404onTokenNotFound(#[case] with_csp: bool) {
    let profiler = Arc::new(ProfilerMock {
        load_profile: Some(Box::new(|token| {
            (token == "found").then(|| Profile::new(token))
        })),
        ..ProfilerMock::default()
    });

    let controller = create_controller(
        Arc::clone(&profiler),
        Arc::new(TwigMock::default()),
        with_csp,
        PhpArray::new(),
    );

    let response = controller
        .toolbar_action(&request("/_wdt/found"), Some("found"))
        .unwrap();
    assert_eq!(200, response.get_status_code());

    let response = controller
        .toolbar_action(&request("/_wdt/notFound"), Some("notFound"))
        .unwrap();
    assert_eq!(404, response.get_status_code());

    assert_eq!(2, profiler.load_profile_calls.load(Ordering::SeqCst));
}

#[test]
fn testSearchBarActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().search_bar_action(&request("/_profiler/search_bar")),
        PROFILER_DISABLED,
    );
}

#[rstest]
#[case::data_set_0(true)]
#[case::data_set_1(false)]
fn testSearchResultsAction(#[case] with_csp: bool) {
    let token = |token: &str, url: &str, status_code: i64| {
        php_array![
            "token" => token,
            "ip" => "127.0.0.1",
            "method" => "GET",
            "url" => url,
            "time" => 0,
            "parent" => Value::Null,
            "status_code" => status_code,
            "virtual_type" => "request",
        ]
    };
    let tokens = vec![
        token("token1", "http://example.com/", 200),
        token("token2", "http://example.com/not_found", 404),
    ];
    let profiler = Arc::new(ProfilerMock {
        find: tokens.clone(),
        ..ProfilerMock::default()
    });
    let twig = Arc::new(TwigMock::default());

    let controller = create_controller(
        Arc::clone(&profiler),
        Arc::clone(&twig),
        with_csp,
        PhpArray::new(),
    );

    let request = Handle::new(
        Request::create_with(
            "/_profiler/empty/search/results",
            Create {
                parameters: php_array![
                    "limit" => 2,
                    "ip" => "127.0.0.1",
                    "method" => "GET",
                    "url" => "http://example.com/",
                ],
                ..Create::default()
            },
        )
        .unwrap(),
    );

    let response = controller.search_results_action(&request, "empty").unwrap();
    assert_eq!(200, response.get_status_code());

    assert_eq!(1, profiler.find_calls.load(Ordering::SeqCst));
    let renders = twig.renders();
    assert_eq!(1, renders.len());
    let (template, context) = &renders[0];
    assert!(template.ends_with("results.html.twig"));

    let nonce = if with_csp {
        Value::from("dummy_nonce")
    } else {
        Value::Null
    };
    let expected = php_array![
        "token" => "empty",
        "profile" => Value::Null,
        "tokens" => PhpArray::list(tokens.into_iter().map(Value::Array)),
        "ip" => "127.0.0.1",
        "method" => "GET",
        "status_code" => Value::Null,
        "url" => "http://example.com/",
        "start" => Value::Null,
        "end" => Value::Null,
        "limit" => 2,
        "panel" => Value::Null,
        "request" => RequestObject::value(request),
        "csp_script_nonce" => nonce.clone(),
        "csp_style_nonce" => nonce,
        "profile_type" => "request",
    ];
    // assertEquals on arrays: the same keys, each value equal; the request
    // is the same object.
    assert_eq!(expected.len(), context.len());
    for (key, value) in expected.iter() {
        let actual = context.get(key).unwrap_or_else(|| panic!("{key:?}"));
        assert!(
            php_value::vectors::phpunit_equals(value, actual),
            "{key:?}: {value:?} != {actual:?}"
        );
    }
}

#[test]
fn testSearchActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().search_bar_action(&request("/_profiler/search")),
        PROFILER_DISABLED,
    );
}

#[test]
fn testPhpinfoActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().phpinfo_action(),
        PROFILER_DISABLED,
    );
}

#[test]
fn testFontActionWithProfilerDisabled() {
    assert_not_found(
        controller_without_profiler().font_action("JetBrainsMono"),
        PROFILER_DISABLED,
    );
}

#[test]
fn testFontActionWithInvalidFontName() {
    let controller = create_controller(
        Arc::new(ProfilerMock::default()),
        Arc::new(TwigMock::default()),
        false,
        PhpArray::new(),
    );

    assert_not_found(
        controller.font_action("InvalidFontName"),
        "Font file \"InvalidFontName.woff2\" not found.",
    );
}

/// `new \DomainException()`.
fn domain_exception() -> Throwable {
    Arc::new(Thrown::new("DomainException", "", 0))
}

/// An `ExceptionDataCollector` that collected a `\DomainException`.
fn exception_data_collector() -> ExceptionDataCollector {
    let mut collector = ExceptionDataCollector::new();
    collector.collect(
        &Request::default(),
        &Response::default(),
        Some(&domain_exception()),
    );
    collector
}

/// `createDumpDataCollector()`, with `dumps` dumps (the mock's
/// `getDumpsCount()`).
fn dump_data_collector(dumps: usize) -> DumpDataCollector {
    let mut collector = DumpDataCollector::default();
    let mut cloner = VarCloner::default();
    for _ in 0..dumps {
        collector
            .dump(&cloner.clone_var(&Value::from("dump")))
            .unwrap();
    }
    collector
}

/// `assertDefaultPanel($expectedPanel, $profile)`.
fn assert_default_panel(expected_panel: &str, profile: &ProfileRef) {
    let collectors_names: Vec<String> = profile
        .get_collectors()
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    let profile_for_mock = Arc::clone(profile);
    let token = profile.get_token();
    let profiler = Arc::new(ProfilerMock {
        load_profile: Some(Box::new(move |t| {
            assert_eq!(token, t);
            Some(Arc::clone(&profile_for_mock))
        })),
        has: collectors_names.clone(),
        ..ProfilerMock::default()
    });

    let expected_template = "expected_template.html.twig";
    let twig = Arc::new(TwigMock {
        exists: vec![
            expected_template.to_owned(),
            "other_template.html.twig".to_owned(),
        ],
        ..TwigMock::default()
    });

    let templates = PhpArray::list(collectors_names.iter().map(|name| {
        let template = if name == expected_panel {
            expected_template
        } else {
            "other_template.html.twig"
        };
        Value::Array(php_array![name.as_str(), template])
    }));

    let _ = create_controller(Arc::clone(&profiler), Arc::clone(&twig), false, templates)
        .panel_action(&Handle::new(Request::default()), &profile.get_token());

    assert!(profiler.load_profile_calls.load(Ordering::SeqCst) >= 1);
    assert!(profiler.has_calls.load(Ordering::SeqCst) >= 1);
    assert!(twig.exists_calls.load(Ordering::SeqCst) >= 1);
    let renders = twig.renders();
    assert_eq!(1, renders.len());
    assert_eq!(expected_template, renders[0].0);
}

#[rstest]
#[case::data_set_0("request", {
    let profile = Profile::new("xxxxxx");
    profile.add_collector(collector(Box::new(RequestDataCollector::default())));
    profile
})]
#[case::data_set_1("exception", {
    let profile = Profile::new("xxxxxx");
    profile.add_collector(collector(Box::new(exception_data_collector())));
    profile
})]
fn testDefaultPanel(#[case] expected_panel: &str, #[case] profile: ProfileRef) {
    assert_default_panel(expected_panel, &profile);
}

#[test]
fn testDumpPanelExceptionPriority() {
    let profile = Profile::new("xxxxxx");
    profile.set_collectors(vec![
        collector(Box::new(exception_data_collector())),
        collector(Box::new(dump_data_collector(0))),
    ]);

    assert_default_panel("exception", &profile);
}

#[test]
fn testDumpPanelWhenDefinedAfterwards() {
    let profile = Profile::new("xxxxxx");
    profile.set_collectors(vec![
        collector(Box::new(dump_data_collector(1))),
        collector(Box::new(exception_data_collector())),
    ]);

    assert_default_panel("exception", &profile);
}

#[test]
fn testDumpPanel() {
    let profile = Profile::new("xxxxxx");
    profile.add_collector(collector(Box::new(dump_data_collector(1))));

    assert_default_panel("dump", &profile);
}
