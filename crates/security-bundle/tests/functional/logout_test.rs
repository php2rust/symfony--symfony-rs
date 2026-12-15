//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\LogoutTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/LogoutTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/LogoutTest.php

use php_value::{PhpArray, php_array};

use super::app::with_test_case;
use super::scenario::{Outcome, Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LogoutTest";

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

/// `$client->request('GET', '/logout')`.
fn logout() -> Step {
    Step::Request("GET", "/logout", PhpArray::new(), PhpArray::new())
}

/// `$this->assertRedirect($response, $location)`.
fn assert_redirect(response: &Outcome, location: &str) {
    assert!(
        (300..400).contains(&response.status()) && response.location().is_some(),
        "Response is not a redirect, got: {response:?}"
    );
    assert_eq!(
        Some(format!("http://localhost{location}").as_str()),
        response.location()
    );
}

#[test]
fn testCsrfTokensAreClearedOnLogout() {
    with_test_case(CLASS, "testCsrfTokensAreClearedOnLogout", |case| {
        let outcomes = run(
            case,
            "LogoutWithoutSessionInvalidation",
            "config.yml",
            vec![
                Step::DisableReboot,
                login(),
                Step::CsrfSet("foo", "bar"),
                logout(),
                Step::CsrfHas("foo"),
            ],
        );
        assert_eq!(Outcome::Bool(false), outcomes[4]);
        assert_recorded(CLASS, "testCsrfTokensAreClearedOnLogout", &outcomes);
    });
}

#[test]
fn testAccessControlDoesNotApplyOnLogout() {
    with_test_case(CLASS, "testAccessControlDoesNotApplyOnLogout", |case| {
        let outcomes = run(case, "Logout", "config_access.yml", vec![login(), logout()]);
        assert_redirect(&outcomes[1], "/");
        assert_recorded(CLASS, "testAccessControlDoesNotApplyOnLogout", &outcomes);
    });
}

#[test]
fn testCookieClearingOnLogout() {
    with_test_case(CLASS, "testCookieClearingOnLogout", |case| {
        let outcomes = run(
            case,
            "Logout",
            "config_cookie_clearing.yml",
            vec![
                Step::Cookie("flavor", "chocolate", 86400, None, "localhost"),
                login(),
                logout(),
                Step::JarGet("flavor"),
            ],
        );
        assert_redirect(&outcomes[2], "/");
        assert_eq!(Outcome::Bool(false), outcomes[3]);
        assert_recorded(CLASS, "testCookieClearingOnLogout", &outcomes);
    });
}

#[test]
fn testEnabledCsrf() {
    with_test_case(CLASS, "testEnabledCsrf", |case| {
        let outcomes = run(
            case,
            "Logout",
            "config_csrf_enabled.yml",
            vec![
                Step::Cookie("flavor", "chocolate", 86400, None, "somedomain"),
                login(),
                logout(),
            ],
        );
        // assertResponseStatusCodeSame(Response::HTTP_FORBIDDEN)
        assert_eq!(403, outcomes[2].status());
        assert_recorded(CLASS, "testEnabledCsrf", &outcomes);
    });
}
