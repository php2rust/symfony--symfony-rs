//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ProfilerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Profiler`,
//! `ProfilerCollectParameter` and `ProfilerExclusions` test cases (`functional_app`). The data
//! sets with `$insulate` true run the requests in a PHP process of their
//! own (`insulate()`), which this port does not have: only the data sets
//! without insulation are ported. Each request's status, whether a
//! profile was made and its collectors are also compared with PHP's
//! (`data/functional/<test case>.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ProfilerTest.php

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::profiler::services::ProfileObject;
use symfony_http_kernel::program::{self, Program};

use super::functional_app::{data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ProfilerTest";

/// `ProfilerController::class`, the controller of the `/profiler` route.
const PROFILER_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\ProfilerController";

/// The program `ProfilerController` is: `indexAction()` gives `new
/// Response('Hello')`.
fn profiler_controller_program() -> Program {
    let name = format!("{PROFILER_CONTROLLER}::indexAction");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name);
    let index_action = Method::new("indexAction", unbound).with_this(|_, _| {
        let response =
            Response::new(Some("Hello"), 200, ResponseHeaderBag::empty()).expect("a response");
        Ok(ControllerResult::Response(Handle::new(response)))
    });
    let mut classes = ClassRegistry::new();
    classes
        .declare_class(Class::new(PROFILER_CONTROLLER).with_method(index_action))
        .expect("ProfilerController");
    Program::new(classes, Registry::default())
}

/// A request of the test: the path, and whether `enableProfiler()` comes
/// first.
type Run = (&'static str, bool);

/// The requests of `test_case`'s test, and whether each has a profile;
/// each request's status and profile are compared with PHP's.
fn run(name: &str, test_case: &str, runs: &[(Run, bool)]) {
    let recorded = &data(test_case).expect("recorded")["kernels"]["config.yml"]["profiler_runs"];
    program::declare(profiler_controller_program());
    with_test_case(CLASS, name, |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => test_case, "root_config" => "config.yml"],
                &PhpArray::new(),
            )
            .expect("createClient");
        for (i, ((path, enable), has_profile)) in runs.iter().enumerate() {
            let (status, has_token, profile) = client.with_mut(|browser| {
                if *enable {
                    browser.enable_profiler().expect("enableProfiler");
                    assert!(
                        browser.get_profile().expect("getProfile").is_none(),
                        "no profile before the request"
                    );
                }
                browser
                    .request("GET", path, RequestOptions::default())
                    .expect("request");
                let (status, has_token) = browser.get_response().expect("getResponse").with(|r| {
                    (
                        r.get_status_code(),
                        r.headers().get("X-Debug-Token", None).is_some(),
                    )
                });
                (
                    status,
                    has_token,
                    browser.get_profile().expect("getProfile"),
                )
            });
            assert_eq!(profile.is_some(), *has_profile, "request {i}: {path}");
            if test_case == "ProfilerExclusions" && !has_profile {
                assert!(!has_token, "request {i}: {path}");
            }
            // PHP's request.
            let expected = &recorded[i];
            assert_eq!(expected[1].as_i64(), Some(status), "request {i}: {path}");
            match &profile {
                Some(value @ Value::Object(object)) => {
                    assert_eq!(expected[2].as_str(), Some(object.class()), "{path}");
                    let collectors: Vec<String> = ProfileObject::of(value)
                        .expect("a Profile")
                        .get_collectors()
                        .into_iter()
                        .map(|(name, _)| name)
                        .collect();
                    let expected: Vec<&str> = expected[3]
                        .as_array()
                        .expect("collector names")
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .collect();
                    assert_eq!(collectors, expected, "{path}");
                }
                Some(other) => panic!("getProfile(): {other:?}"),
                None => assert!(expected[2].is_null(), "request {i}: {path}"),
            }
        }
    });
}

#[test]
fn testProfilerIsDisabled() {
    // `$insulate` false.
    run(
        "testProfilerIsDisabled",
        "Profiler",
        &[
            (("/profiler", false), false),
            (("/profiler", true), true),
            (("/profiler", false), false),
        ],
    );
}

#[test]
fn testProfilerExclusions() {
    // `$insulate` false.
    run(
        "testProfilerExclusions",
        "ProfilerExclusions",
        &[
            // a request whose path matches "excluded_paths" is not
            // profiled and gets no debug token
            (("/session", false), false),
            // a response whose status code matches "excluded_http_codes"
            // is not profiled either
            (("/not-found", false), false),
            // any other request is still profiled
            (("/profiler", false), true),
        ],
    );
}

#[test]
fn testProfilerCollectParameter() {
    // `$insulate` false.
    run(
        "testProfilerCollectParameter",
        "ProfilerCollectParameter",
        &[
            (("/profiler", false), false),
            (("/profiler?profile=1", false), true),
            (("/profiler", false), false),
        ],
    );
}
