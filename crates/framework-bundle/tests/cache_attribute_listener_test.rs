//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\CacheAttributeListenerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `CacheAttributeListener` test case (`functional_app`); the classes the
//! test file declares are `functional_cache_attribute_controller`. Each
//! response is also compared with PHP's
//! (`data/functional/CacheAttributeListener.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/CacheAttributeListenerTest.php
#![allow(non_snake_case)]

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use php2rs_rustfony_framework_bundle::test::{SharedClient, WebTestCase};
use rstest::rstest;
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_kernel::program;
use symfony_security_core::user::InMemoryUser;

use super::functional_app::{AbstractWebTestCase, data, with_test_case};
use super::functional_cache_attribute_controller::with_attributes_controller_program;

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\CacheAttributeListenerTest";

/// `sprintf('"%s"', hash('sha256', '12345'))`.
fn etag() -> String {
    let mut etag = String::from("\"");
    for byte in Sha256::digest(b"12345") {
        let _ = write!(etag, "{byte:02x}");
    }
    etag.push('"');
    etag
}

/// PHP's response for a logged in (or anonymous) user, with (or without)
/// the post's `ETag`: `[logged in, If-None-Match, status, content,
/// location, etag, cache-control]`.
fn recorded(uri: &str, logged_in: bool, if_none_match: Option<&str>) -> &'static Json {
    data("CacheAttributeListener").expect("recorded")["kernels"]["config.yml"]["cache_attribute"]
        [uri]
        .as_array()
        .expect("the recorded requests")
        .iter()
        .find(|r| r[0] == logged_in && r[1].as_str() == if_none_match)
        .expect("a recorded request")
}

/// `self::createClient(['test_case' => 'CacheAttributeListener'])`, an
/// optional `loginUser()`, then `$client->request('GET', $uri, [], [],
/// $server)`; the response as PHP's recording gives it.
fn request(
    case: &WebTestCase<AbstractWebTestCase>,
    uri: &str,
    logged_in: bool,
    if_none_match: Option<&str>,
) -> Json {
    let client: SharedClient = case
        .create_client(
            &php_array!["test_case" => "CacheAttributeListener"],
            &PhpArray::new(),
        )
        .expect("createClient");
    if logged_in {
        let user = InMemoryUser::new(
            Some("the-username"),
            Some("the-password"),
            vec!["ROLE_USER".to_owned()],
            true,
        )
        .expect("user");
        client
            .with_mut(|browser| browser.login_user(Arc::new(user), "main", PhpArray::new()))
            .expect("loginUser");
    }
    let mut options = RequestOptions::default();
    if let Some(if_none_match) = if_none_match {
        options.server = php_array!["HTTP_IF_NONE_MATCH" => if_none_match];
    }
    client.with_mut(|browser| {
        browser.request("GET", uri, options).expect("request");
        let response = browser.get_response().expect("getResponse");
        response.with(|r| {
            let header = |name: &str| {
                r.headers()
                    .get(name, None)
                    .map(|v| v.to_string_lossy().into_owned())
            };
            serde_json::json!([
                logged_in,
                if_none_match,
                r.get_status_code(),
                r.get_content()
                    .map(|c| String::from_utf8_lossy(c.as_bytes()).into_owned()),
                header("location"),
                header("etag"),
                header("cache-control"),
            ])
        })
    })
}

/// Runs `f` with the test case `name` and the controller program.
fn with_case(name: &str, f: impl FnOnce(&WebTestCase<AbstractWebTestCase>)) {
    program::declare(with_attributes_controller_program());
    with_test_case(CLASS, name, f);
}

#[rstest]
#[case::root("/")]
#[case::cache_first("/cache-first")]
fn testAnonymousUserWithEtag(#[case] uri: &str) {
    with_case(
        &format!("testAnonymousUserWithEtag-{uri}").replace('/', "_"),
        |case| {
            let etag = etag();
            let response = request(case, uri, false, Some(&etag));
            assert_eq!(302, response[2]);
            assert_eq!("http://localhost/login", response[4]);
            assert_eq!(Json::Null, response[5]);
            assert_eq!(*recorded(uri, false, Some(&etag)), response);
        },
    );
}

#[rstest]
#[case::root("/")]
#[case::cache_first("/cache-first")]
fn testAnonymousUserWithoutEtag(#[case] uri: &str) {
    with_case(
        &format!("testAnonymousUserWithoutEtag-{uri}").replace('/', "_"),
        |case| {
            let response = request(case, uri, false, None);
            assert_eq!(302, response[2]);
            assert_eq!("http://localhost/login", response[4]);
            assert_eq!(Json::Null, response[5]);
            assert_eq!(*recorded(uri, false, None), response);
        },
    );
}

#[rstest]
#[case::root("/")]
#[case::cache_first("/cache-first")]
fn testLoggedInUserWithEtag(#[case] uri: &str) {
    with_case(
        &format!("testLoggedInUserWithEtag-{uri}").replace('/', "_"),
        |case| {
            let etag = etag();
            let response = request(case, uri, true, Some(&etag));
            assert_eq!(304, response[2]);
            assert_eq!("", response[3]);
            assert_eq!(*recorded(uri, true, Some(&etag)), response);
        },
    );
}

#[rstest]
#[case::root("/")]
#[case::cache_first("/cache-first")]
fn testLoggedInUserWithoutEtag(#[case] uri: &str) {
    with_case(
        &format!("testLoggedInUserWithoutEtag-{uri}").replace('/', "_"),
        |case| {
            let response = request(case, uri, true, None);
            assert_eq!(200, response[2]);
            assert_eq!("Hi there!", response[3]);
            assert_eq!(*recorded(uri, true, None), response);
        },
    );
}

#[test]
fn testLintExpressions() {
    with_test_case(CLASS, "testLintExpressions", |case| {
        let kernel = case
            .boot_kernel(&php_array!["test_case" => "CacheAttributeListener"])
            .expect("bootKernel");
        let mut application = Application::new(kernel).expect("new Application");
        let mut tester = CommandTester::new(application.find("lint:expressions").expect("find"));

        let status = tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .expect("execute");
        let display = tester.get_display(false).expect("getDisplay");
        assert_eq!(0, status, "{display}");
        assert!(
            display.contains("All 1 expressions are valid."),
            "{display}"
        );
    });
}
