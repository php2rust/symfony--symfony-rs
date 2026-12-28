//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\JsonLoginTest.php.
//!
//! Each test's request is also compared with PHP's
//! (`data/functional/JsonLoginTest.json`). The responses are
//! `JsonResponse`s: their JSON content is compared decoded, as upstream
//! does.
//!
//! Upstream: symfony/security-bundle Tests/Functional/JsonLoginTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::json_login_bundle;
use super::scenario::{Outcome, Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\JsonLoginTest";

/// The request every test sends: `POST /chk` with the password
/// `password`.
fn login(password: &'static str) -> Step {
    Step::Json(
        "POST",
        "/chk",
        if password == "foo" {
            r#"{"user": {"login": "dunglas", "password": "foo"}}"#
        } else {
            r#"{"user": {"login": "dunglas", "password": "bad"}}"#
        },
    )
}

/// `json_decode($response->getContent(), true)`.
fn decoded(response: &Outcome) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(response.content().as_bytes(), 512, false)
        .expect("JSON content")
}

/// Runs the test `name` on the root config `root_config`, and checks the
/// status and the decoded content.
fn check(name: &str, root_config: &str, password: &'static str, status: i64, expected: &Value) {
    program::declare(json_login_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "JsonLogin", root_config, vec![login(password)]);
        assert_eq!(status, outcomes[0].status());
        assert_eq!(*expected, decoded(&outcomes[0]));
        assert_recorded(CLASS, name, &outcomes);
    });
}

#[test]
fn testDefaultJsonLoginSuccess() {
    check(
        "testDefaultJsonLoginSuccess",
        "config.yml",
        "foo",
        200,
        &Value::Array(php_array!["message" => "Welcome @dunglas!"]),
    );
}

#[test]
fn testDefaultJsonLoginFailure() {
    check(
        "testDefaultJsonLoginFailure",
        "config.yml",
        "bad",
        401,
        &Value::Array(php_array!["error" => "Invalid credentials."]),
    );
}

#[test]
fn testCustomJsonLoginSuccess() {
    check(
        "testCustomJsonLoginSuccess",
        "custom_handlers.yml",
        "foo",
        200,
        &Value::Array(php_array!["message" => "Good game @dunglas!"]),
    );
}

#[test]
fn testCustomJsonLoginFailure() {
    check(
        "testCustomJsonLoginFailure",
        "custom_handlers.yml",
        "bad",
        500,
        &Value::Array(php_array!["message" => "Something went wrong"]),
    );
}
