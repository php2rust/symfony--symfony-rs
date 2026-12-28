//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SessionTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Session` test
//! case (`functional_app`); `SessionController` is
//! `functional_session_controller`. Each response is also compared with
//! PHP's (`data/functional/Session.json`). `getConfigs()` gives each test
//! with and without `insulate()`: only the case without insulation is
//! ported, as an insulated request runs in a PHP process of its own.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SessionTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use php2rs_rustfony_framework_bundle::test::SharedClient;
use rstest::rstest;
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_dom_crawler::crawler::Crawler;
use symfony_http_foundation::php_session::{self, Status};
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::program;

use super::functional_app::{Case, data, with_test_case};
use super::functional_client::client;
use super::functional_session_controller::session_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SessionTest";

/// PHP's responses of the scenario `name`: `[path, status, content,
/// cache-control]` (`[client, path, ...]` for two clients).
fn recorded(name: &str) -> &'static [Json] {
    data("Session").expect("recorded")["kernels"]["config.yml"]["sessions"][name]
        .as_array()
        .expect("a recorded scenario")
}

/// `$crawler->text()`.
fn text(crawler: &Crawler) -> String {
    crawler.text(None, true).expect("text")
}

/// The client's last response compared with PHP's `recorded` one.
fn assert_recorded(client: &SharedClient, recorded: &[Json]) {
    let (status, content, cache_control) = client.with(|browser| {
        let response = browser.get_response().expect("getResponse");
        response.with(|r| {
            (
                r.get_status_code(),
                r.get_content()
                    .map(|c| String::from_utf8_lossy(c.as_bytes()).into_owned()),
                r.headers()
                    .get("cache-control", None)
                    .map(|v| v.to_string_lossy().into_owned()),
            )
        })
    });
    assert_eq!(recorded[1].as_i64(), Some(status), "{}", recorded[0]);
    assert_eq!(recorded[2].as_str(), content.as_deref(), "{}", recorded[0]);
    assert_eq!(
        recorded[3].as_str(),
        cache_control.as_deref(),
        "{}",
        recorded[0]
    );
}

/// `$client->request('GET', $path)`.
fn get(client: &SharedClient, path: &str) -> Crawler {
    client.with_mut(|browser| {
        browser
            .request("GET", path, RequestOptions::default())
            .expect("request")
    })
}

/// `createClient(['test_case' => 'Session', 'root_config' => $config])`,
/// then `insulate()` when asked.
fn create_client(case: &Case, config: &str, insulate: bool) -> SharedClient {
    let client = case
        .create_client(
            &php_array!["test_case" => "Session", "root_config" => config],
            &PhpArray::new(),
        )
        .expect("createClient");
    if insulate {
        client
            .with_mut(|browser| browser.insulate(true))
            .expect("insulate");
    }
    client
}

/// Tests session attributes persist.
#[rstest]
#[case::not_insulated("config.yml", false)]
fn testWelcome(#[case] config: &str, #[case] insulate: bool) {
    program::declare(session_controller_program());
    let recorded = recorded("welcome");
    with_test_case(CLASS, "testWelcome", |case| {
        let client = create_client(case, config, insulate);

        // no session
        let crawler = get(&client, "/session");
        assert!(text(&crawler).contains("You are new here and gave no name."));
        assert_recorded(&client, recorded[0].as_array().expect("response"));

        // remember name
        let crawler = get(&client, "/session/drak");
        assert!(text(&crawler).contains("Hello drak, nice to meet you."));
        assert_recorded(&client, recorded[1].as_array().expect("response"));

        // prove remembered name
        let crawler = get(&client, "/session");
        assert!(text(&crawler).contains("Welcome back drak, nice to meet you."));
        assert_recorded(&client, recorded[2].as_array().expect("response"));

        // clear session
        let crawler = get(&client, "/session_logout");
        assert!(text(&crawler).contains("Session cleared."));
        assert_recorded(&client, recorded[3].as_array().expect("response"));

        // prove cleared session
        let crawler = get(&client, "/session");
        assert!(text(&crawler).contains("You are new here and gave no name."));
        assert_recorded(&client, recorded[4].as_array().expect("response"));

        // prepare session programatically
        let session = client
            .with_mut(KernelBrowserMethods::get_session)
            .expect("getSession")
            .expect("a session");
        session.set("name", "drak".into()).expect("set");
        session.save().expect("save");

        // ensure session can be saved multiple times without being reset
        let session = client
            .with_mut(KernelBrowserMethods::get_session)
            .expect("getSession")
            .expect("a session");
        session.set("foo", "bar".into()).expect("set");
        session.save().expect("save");

        // prove remembered name from programatically prepared session
        let crawler = get(&client, "/session");
        assert!(text(&crawler).contains("Welcome back drak, nice to meet you."));
        assert_recorded(&client, recorded[5].as_array().expect("response"));
    });
}

/// Tests flash messages work in practice.
#[rstest]
#[case::not_insulated("config.yml", false)]
fn testFlash(#[case] config: &str, #[case] insulate: bool) {
    program::declare(session_controller_program());
    let recorded = recorded("flash");
    with_test_case(CLASS, "testFlash", |case| {
        let client = create_client(case, config, insulate);

        // set flash
        get(&client, "/session_setflash/Hello%20world.");
        assert_recorded(&client, recorded[0].as_array().expect("response"));

        // check flash displays on redirect
        let crawler = client
            .with_mut(symfony_browser_kit::AbstractBrowser::follow_redirect)
            .expect("followRedirect");
        assert!(text(&crawler).contains("Hello world."));
        assert_recorded(&client, recorded[1].as_array().expect("response"));

        // check flash is gone
        let crawler = get(&client, "/session_showflash");
        assert!(text(&crawler).contains("No flash was set."));
        assert_recorded(&client, recorded[2].as_array().expect("response"));
    });
}

/// See if two separate insulated clients can run without polluting each
/// other's session data.
#[rstest]
#[case::not_insulated("config.yml", false)]
fn testTwoClients(#[case] config: &str, #[case] insulate: bool) {
    program::declare(session_controller_program());
    let recorded = recorded("two_clients");
    with_test_case(CLASS, "testTwoClients", |case| {
        // start first client
        let client1 = create_client(case, config, insulate);

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        // start second client
        let client2 = create_client(case, config, insulate);

        let steps: [(&SharedClient, &str, &str); 9] = [
            // new session, so no name set.
            (&client1, "/session", "You are new here and gave no name."),
            // set name of client1
            (
                &client1,
                "/session/client1",
                "Hello client1, nice to meet you.",
            ),
            // no session for client2
            (&client2, "/session", "You are new here and gave no name."),
            // remember name client2
            (
                &client2,
                "/session/client2",
                "Hello client2, nice to meet you.",
            ),
            // prove remembered name of client1
            (
                &client1,
                "/session",
                "Welcome back client1, nice to meet you.",
            ),
            // prove remembered name of client2
            (
                &client2,
                "/session",
                "Welcome back client2, nice to meet you.",
            ),
            // clear client1
            (&client1, "/session_logout", "Session cleared."),
            // prove client1 data is cleared
            (&client1, "/session", "You are new here and gave no name."),
            // prove remembered name of client2 remains untouched.
            (
                &client2,
                "/session",
                "Welcome back client2, nice to meet you.",
            ),
        ];
        for ((client, path, expected), recorded) in steps.into_iter().zip(recorded) {
            let crawler = get(client, path);
            assert!(text(&crawler).contains(expected), "{path}");
            assert_recorded(client, &recorded.as_array().expect("response")[1..]);
        }
    });
}

#[rstest]
#[case::not_insulated("config.yml", false)]
fn testCorrectCacheControlHeadersForCacheableAction(#[case] config: &str, #[case] insulate: bool) {
    program::declare(session_controller_program());
    let recorded = recorded("cacheable");
    with_test_case(
        CLASS,
        "testCorrectCacheControlHeadersForCacheableAction",
        |case| {
            let client = create_client(case, config, insulate);

            get(&client, "/cacheable");

            let cache_control = client.with(|browser| {
                let response = browser.get_response().expect("getResponse");
                response.with(|r| {
                    r.headers()
                        .get("cache-control", None)
                        .map(|v| v.to_string_lossy().into_owned())
                })
            });
            assert_eq!(Some("public, s-maxage=100"), cache_control.as_deref());
            assert_recorded(&client, recorded[0].as_array().expect("response"));
        },
    );
}

/// `native_sessions` of the recording: the session's name, then PHP's
/// `session_status()` (2 is `PHP_SESSION_ACTIVE`, 1 is
/// `PHP_SESSION_NONE`) after the request, after the next request, and
/// around the kernel's shutdown.
fn recorded_native() -> &'static Json {
    &data("SessionNative").expect("recorded")["kernels"]["config_native.yml"]["native_sessions"]
}

/// `session_status()`, as PHP's constant.
fn session_status() -> i64 {
    match php_session::session_status() {
        Status::Disabled => 0,
        Status::None => 1,
        Status::Active => 2,
    }
}

/// `session_abort()` at the end of a test that left the session open.
struct AbortSession;

impl Drop for AbortSession {
    fn drop(&mut self) {
        if php_session::session_status() == Status::Active {
            let _ = php_session::session_abort();
        }
    }
}

/// `$client->request('GET', '/session/drak')`, then the session's name.
fn open_native_session(client: &SharedClient) -> String {
    get(client, "/session/drak");
    let session = client
        .with_mut(KernelBrowserMethods::get_session)
        .expect("getSession")
        .expect("a session");
    session
        .get("name", Value::Null)
        .expect("the name")
        .to_php_string()
        .expect("a name")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testKernelShutdownClosesTheNativeSession() {
    program::declare(session_controller_program());
    let recorded = recorded_native();
    with_test_case(CLASS, "testKernelShutdownClosesTheNativeSession", |case| {
        let client = create_client(case, "config_native.yml", false);
        let _abort = AbortSession;

        assert_eq!(recorded[0].as_str(), Some(&*open_native_session(&client)));
        assert_eq!(recorded[3].as_i64(), Some(session_status()));

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        assert_eq!(recorded[4].as_i64(), Some(session_status()));
    });
}

#[test]
fn testNextRequestClosesTheNativeSessionOpenedByTheTest() {
    program::declare(session_controller_program());
    let recorded = recorded_native();
    with_test_case(
        CLASS,
        "testNextRequestClosesTheNativeSessionOpenedByTheTest",
        |case| {
            let client = create_client(case, "config_native.yml", false);
            let _abort = AbortSession;

            assert_eq!(recorded[0].as_str(), Some(&*open_native_session(&client)));
            assert_eq!(recorded[1].as_i64(), Some(session_status()));

            get(&client, "/cacheable");

            assert_eq!(recorded[2].as_i64(), Some(session_status()));
        },
    );
}

/// `$client->getSession()`.
fn get_session(client: &SharedClient) -> Arc<dyn SessionInterface> {
    client
        .with_mut(KernelBrowserMethods::get_session)
        .expect("getSession")
        .expect("a session")
}

/// `createClient(['test_case' => 'Session', 'root_config' => $config,
/// 'debug' => true])`.
fn debug_client(case: &Case, config: &str) -> SharedClient {
    client(
        case,
        &php_array!["test_case" => "Session", "root_config" => config, "debug" => true],
    )
}

/// `$session->get('obj')->foo`.
fn foo(session: &Arc<dyn SessionInterface>) -> Value {
    let object = session.get("obj", Value::Null).expect("get");
    object
        .as_object()
        .and_then(|object| object.property(b"foo"))
        .unwrap_or_default()
}

/// `$object->foo = $text`.
fn set_foo(object: &Value, text: &str) {
    object
        .as_object()
        .and_then(|object| object.property_store())
        .expect("a stdClass")
        .set("foo", Value::from(text));
}

#[test]
fn testChangesWithoutSetAreNotSavedWithIsolatedAttributes() {
    with_test_case(CLASS, "testChangesNotSavedIsolated", |case| {
        let client = debug_client(case, "config_isolate_attributes.yml");

        let object = StdClass::object(php_array!["foo" => "bar"]);
        let session = get_session(&client);
        session.set("obj", object.clone()).expect("set");
        set_foo(&object, "baz");
        session.save().expect("save");

        let session = get_session(&client);
        assert_eq!(Value::from("bar"), foo(&session));
        set_foo(&session.get("obj", Value::Null).expect("get"), "baz");
        assert_eq!(Value::from("baz"), foo(&session));
        session.save().expect("save");

        assert_eq!(Value::from("bar"), foo(&get_session(&client)));
        let bag = || get_session(&client).get_bag("attributes").expect("getBag");
        assert!(!Arc::ptr_eq(&bag(), &bag()));
    });
}

#[test]
fn testChangesWithoutSetAreReportedInDebugMode() {
    with_test_case(CLASS, "testChangesReported", |case| {
        let client = debug_client(case, "config.yml");

        let session = get_session(&client);
        session
            .set("obj", StdClass::object(php_array!["foo" => "bar"]))
            .expect("set");
        session.save().expect("save");

        let session = get_session(&client);
        set_foo(&session.get("obj", Value::Null).expect("get"), "baz");

        let ((), deprecations) =
            symfony_deprecation_contracts::collect(|| session.save().expect("save"));
        let messages: Vec<String> = deprecations
            .into_iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect();
        assert_eq!(
            vec![
                "Since symfony/http-foundation 8.2: Saving changes made to the value of session attribute \"obj\" without calling \"set()\" afterwards is deprecated; call \"set()\" with the changed value instead."
            ],
            messages
        );

        assert_eq!(Value::from("baz"), foo(&get_session(&client)));
    });
}

/// `getCreated()` and `getLastUsed()` of the session of the last request.
fn metadata(client: &SharedClient) -> (i64, i64) {
    let bag = client.with_mut(|browser| {
        let request = browser.get_request().expect("getRequest");
        request
            .with_mut(symfony_http_foundation::request::Request::get_session)
            .expect("getSession")
            .get_metadata_bag()
    });
    (
        bag.get_created().expect("getCreated"),
        bag.get_last_used().expect("getLastUsed"),
    )
}

#[test]
fn testMetadataBagFollowsTheClock() {
    program::declare(session_controller_program());
    let _clock = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time("2020-01-01 00:00:00 UTC").expect("mockTime");
    with_test_case(CLASS, "testMetadataBagFollowsTheClock", |case| {
        let created = 1_577_836_800;
        let client = create_client(case, "config.yml", false);

        get(&client, "/session/drak");
        assert_eq!((created, created), metadata(&client));

        clock.sleep(3600.into()).expect("sleep");
        get(&client, "/session");
        assert_eq!((created, created), metadata(&client));

        clock.sleep(60.into()).expect("sleep");
        get(&client, "/session");
        assert_eq!((created, created + 3600), metadata(&client));
    });
}
