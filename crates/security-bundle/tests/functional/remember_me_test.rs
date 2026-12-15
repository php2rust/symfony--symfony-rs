//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\RememberMeTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/RememberMeTest.json`; the cookies' values aside).
//! `testUserChangeInvalidatesRememberMeCookie` runs its three data sets:
//! the port's `PersistentRememberMeHandler` binds the signature
//! properties, so none is skipped.
//!
//! Upstream: symfony/security-bundle Tests/Functional/RememberMeTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::remember_me_bundle;
use super::scenario::{Outcome, Step, assert_recorded, run_with};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\RememberMeTest";

/// `$client->request('POST', '/login', ['_username' => 'johannes',
/// '_password' => 'test'])`.
fn login() -> Step {
    Step::Request(
        "POST",
        "/login",
        php_array!["_username" => "johannes", "_password" => "test"],
        PhpArray::new(),
    )
}

/// `$client->request('GET', $path)`.
fn get(path: &'static str) -> Step {
    Step::Request("GET", path, PhpArray::new(), PhpArray::new())
}

/// `assertRedirect($response, $location)`: a 302 to the absolute URL of
/// `$location`.
fn assert_redirect(outcome: &Outcome, location: &str) {
    assert_eq!(302, outcome.status());
    assert_eq!(
        Some(format!("http://localhost{location}").as_str()),
        outcome.location()
    );
}

/// Runs the scenario `name` of the `RememberMe` test case.
fn scenario(name: &str, root_configs: &[&str], steps: Vec<Step>) -> Vec<Outcome> {
    program::declare(remember_me_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(case, "RememberMe", root_configs, false, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

#[rstest]
#[case::session("testRememberMe #0", "config_session.yml")]
#[case::persistent("testRememberMe #1", "config_persistent.yml")]
fn testRememberMe(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(
        name,
        &["config.yml", root_config],
        vec![
            login(),
            get("/profile"),
            Step::Expire("MOCKSESSID"),
            get("/profile"),
            get("/logout"),
            Step::JarGet("REMEMBERME"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(302, outcomes[0].status());
    assert_eq!("johannes", outcomes[1].content());
    assert_eq!(
        "johannes",
        outcomes[3].content(),
        "Not logged in after resetting session."
    );
    assert_eq!(302, outcomes[4].status(), "Logout unsuccessful.");
    assert_eq!(&Outcome::Bool(false), last);
}

#[test]
fn testUserChangeClearsCookie() {
    let outcomes = scenario(
        "testUserChangeClearsCookie",
        &["clear_on_change_config.yml"],
        vec![
            login(),
            Step::SaveCookie("REMEMBERME"),
            Step::ChangePassword,
            get("/profile"),
            Step::JarGet("REMEMBERME"),
            Step::RestoreCookie,
            get("/profile"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(302, outcomes[0].status());
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_redirect(&outcomes[3], "/login");
    assert_eq!(Outcome::Bool(false), outcomes[4]);
    assert_redirect(last, "/login");
}

#[rstest]
#[case::signature(
    "testUserChangeInvalidatesRememberMeCookie #0",
    "clear_on_change_config.yml"
)]
#[case::persistent(
    "testUserChangeInvalidatesRememberMeCookie #1",
    "clear_on_change_persistent_config.yml"
)]
#[case::explicit_persistent(
    "testUserChangeInvalidatesRememberMeCookie #2",
    "clear_on_change_explicit_persistent_config.yml"
)]
fn testUserChangeInvalidatesRememberMeCookie(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(
        name,
        &[root_config],
        vec![
            login(),
            Step::JarGet("REMEMBERME"),
            Step::Expire("MOCKSESSID"),
            Step::ChangePassword,
            get("/profile"),
            Step::JarGet("REMEMBERME"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(302, outcomes[0].status());
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_redirect(&outcomes[4], "/login");
    assert_eq!(&Outcome::Bool(false), last);
}

#[test]
fn testSessionLessRememberMeLogout() {
    let outcomes = scenario(
        "testSessionLessRememberMeLogout",
        &["stateless_config.yml"],
        vec![
            login(),
            // `session_name()`: PHP's default session name.
            Step::Expire("PHPSESSID"),
            Step::JarCookie("REMEMBERME"),
            get("/logout"),
            Step::JarGet("REMEMBERME"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    let Outcome::Jar(cookie) = &outcomes[2] else {
        panic!("REMEMBERME: {:?}", outcomes[2]);
    };
    assert_eq!(Some("lax"), cookie.4.as_deref());
    assert_eq!(302, outcomes[3].status(), "Logout unsuccessful.");
    assert_eq!(&Outcome::Bool(false), last);
}
