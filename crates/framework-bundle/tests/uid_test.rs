//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\UidTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Uid` test
//! case (`functional_app`); `UidController` is in
//! `functional_uid_controller`. The test makes new uids; PHP recorded its
//! requests with fixed ones (`data/functional/Uid.json`), which this port
//! replays and compares.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/UidTest.php
#![allow(non_snake_case)]

use php_value::{PhpArray, php_array};
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::web_test_case::SharedClient;

use super::functional_app::{Case, data, with_test_case};
use super::functional_uid_controller::uid_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\UidTest";

/// What PHP recorded with the root config `root_config`.
fn recorded(root_config: &str) -> &'static Json {
    &data("Uid").expect("recorded")["kernels"][root_config]["uid_runs"]
}

/// `createClient(['test_case' => 'Uid', 'root_config' => $rootConfig])`.
fn client(case: &Case, root_config: &str) -> SharedClient {
    case.create_client(
        &php_array!["test_case" => "Uid", "root_config" => root_config],
        &PhpArray::new(),
    )
    .expect("createClient")
}

#[test]
fn testArgumentValueResolverDisabled() {
    symfony_http_kernel::program::declare(uid_controller_program());
    with_test_case(CLASS, "testArgumentValueResolverDisabled", |case| {
        let recorded = recorded("config_disabled.yml");
        let client = client(case, "config_disabled.yml");
        let error = client.with_mut(|browser| {
            browser.catch_exceptions(false);
            browser
                .request(
                    "GET",
                    "/1/uuid-v1/a9cbf4d0-0b1e-11ef-9262-0242ac120002",
                    RequestOptions::default(),
                )
                .expect_err("Throwable")
        });
        let message = error.to_string();
        // `/UidController::anyFormat.+\$userId/`.
        let matches = message
            .find("UidController::anyFormat")
            .and_then(|at| message.get(at + "UidController::anyFormat".len() + 1..))
            .is_some_and(|rest| rest.contains("$userId"));
        assert!(matches, "{message}");
        // PHP's TypeError, but for where it was called.
        let expected = recorded[1].as_str().expect("message");
        assert_eq!(recorded[0], "TypeError");
        assert!(expected.starts_with(&message), "{message}");
    });
}

#[test]
fn testArgumentValueResolverEnabled() {
    symfony_http_kernel::program::declare(uid_controller_program());
    with_test_case(CLASS, "testArgumentValueResolverEnabled", |case| {
        let client = client(case, "config_enabled.yml");
        for run in recorded("config_enabled.yml").as_array().expect("runs") {
            let path = run[0].as_str().expect("path");
            let (status, content) = client.with_mut(|browser| {
                browser
                    .request("GET", path, RequestOptions::default())
                    .expect("request");
                browser.get_response().expect("getResponse").with(|r| {
                    (
                        r.get_status_code(),
                        r.get_content()
                            .map_or_default(|c| c.to_string_lossy().into_owned()),
                    )
                })
            });
            assert_eq!(run[1].as_i64(), Some(status), "{path}");
            if let Some(expected) = run[2].as_str() {
                assert_eq!(expected, content, "{path}");
            }
        }
    });
}
