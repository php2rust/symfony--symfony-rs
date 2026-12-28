//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\AuthenticatorTest.php.
//!
//! Each test's requests are also compared with PHP's
//! (`data/functional/AuthenticatorTest.json`; the cookies' values aside).
//!
//! Upstream: symfony/security-bundle Tests/Functional/AuthenticatorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::authenticator_bundle;
use super::scenario::{Outcome, Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\AuthenticatorTest";

/// `$client->request('GET', $path)`.
fn get(path: &'static str) -> Step {
    Step::Request("GET", path, PhpArray::new(), PhpArray::new())
}

/// `$client->request('POST', $path, ['_username' => $username,
/// '_password' => $password])`.
fn post(path: &'static str, username: &str, password: &str) -> Step {
    Step::Request(
        "POST",
        path,
        php_array!["_username" => username, "_password" => password],
        PhpArray::new(),
    )
}

/// `GET /profile` with the `X-USER-EMAIL` header.
fn profile(email: &str) -> Step {
    Step::Request(
        "GET",
        "/profile",
        PhpArray::new(),
        php_array!["HTTP_X-USER-EMAIL" => email],
    )
}

/// `json_decode($content, true)`.
fn decoded(outcome: &Outcome) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(outcome.content().as_bytes(), 512, false)
        .expect("JSON content")
}

/// Runs the scenario `name` on the root config `root_config`.
fn scenario(name: &str, root_config: &str, steps: Vec<Step>) -> Vec<Outcome> {
    program::declare(authenticator_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "Authenticator", root_config, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

/// `assertResponseRedirects($location)`.
fn assert_redirects(outcome: &Outcome, location: &str) {
    assert!((300..400).contains(&outcome.status()), "{outcome:?}");
    assert_eq!(Some(location), outcome.location());
}

#[rstest]
#[case::within("testFirewallUserProvider #0", "jane@example.org", true)]
#[case::outside("testFirewallUserProvider #1", "john@example.org", false)]
fn testFirewallUserProvider(#[case] name: &str, #[case] email: &str, #[case] within: bool) {
    let outcomes = scenario(name, "firewall_user_provider.yml", vec![profile(email)]);
    let Some(outcome) = outcomes.first() else {
        return;
    };
    let expected = if within {
        php_array!["email" => email]
    } else {
        php_array!["error" => "Invalid credentials."]
    };
    assert_eq!(Value::Array(expected), decoded(outcome));
}

#[rstest]
#[case::within("testWithoutUserProvider #0", "jane@example.org")]
#[case::outside("testWithoutUserProvider #1", "john@example.org")]
fn testWithoutUserProvider(#[case] name: &str, #[case] email: &str) {
    let outcomes = scenario(name, "no_user_provider.yml", vec![profile(email)]);
    let Some(outcome) = outcomes.first() else {
        return;
    };
    assert_eq!(Value::Array(php_array!["email" => email]), decoded(outcome));
}

#[rstest]
#[case::main(
    "testLoginUsersWithMultipleFirewalls #0",
    "jane@example.org",
    "/main/login/check",
    "/main/user_profile"
)]
#[case::custom(
    "testLoginUsersWithMultipleFirewalls #1",
    "john@example.org",
    "/custom/login/check",
    "/custom/user_profile"
)]
fn testLoginUsersWithMultipleFirewalls(
    #[case] name: &str,
    #[case] username: &str,
    #[case] check: &'static str,
    #[case] profile: &'static str,
) {
    let outcomes = scenario(
        name,
        "multiple_firewall_user_provider.yml",
        vec![
            get("/main/login/check"),
            post(check, username, "test"),
            get(profile),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirects(&outcomes[1], profile);
    assert_eq!(format!("Welcome {username}!"), last.content());
}

#[test]
fn testMultipleFirewalls() {
    let outcomes = scenario(
        "testMultipleFirewalls",
        "multiple_firewalls.yml",
        vec![
            post("/firewall1/login", "jane@example.org", "test"),
            get("/firewall2/profile"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirects(last, "http://localhost/login");
}

#[test]
fn testCustomSuccessHandler() {
    let outcomes = scenario(
        "testCustomSuccessHandler",
        "custom_handlers.yml",
        vec![
            post("/firewall1/login", "jane@example.org", "test"),
            post("/firewall1/dummy_login", "jane@example.org", "test"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirects(&outcomes[0], "http://localhost/firewall1/test");
    assert_redirects(last, "http://localhost/firewall1/dummy");
}

#[test]
fn testCustomFailureHandler() {
    let outcomes = scenario(
        "testCustomFailureHandler",
        "custom_handlers.yml",
        vec![
            post("/firewall1/login", "jane@example.org", "wrong"),
            post("/firewall1/dummy_login", "jane@example.org", "wrong"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirects(&outcomes[0], "http://localhost/firewall1/login");
    assert_redirects(last, "http://localhost/firewall1/dummy_login");
}
