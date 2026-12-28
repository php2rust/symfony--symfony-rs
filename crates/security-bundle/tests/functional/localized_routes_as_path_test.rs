//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\LocalizedRoutesAsPathTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/LocalizedRoutesAsPathTest.json`; the cookies' values
//! aside). The data sets (`getLocales()`: `en`, `de`) are cases.
//!
//! Upstream: symfony/security-bundle Tests/Functional/LocalizedRoutesAsPathTest.php

use php2rs_compatibility_tools::value::php_array;
use rstest::rstest;

use super::form_login_test::{assert_redirect, get, scenario};
use super::scenario::{Outcome, Step};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LocalizedRoutesAsPathTest";

/// The text of a [`Step::Text`].
fn text(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Text(text) => text,
        other => panic!("not a text: {other:?}"),
    }
}

#[rstest]
#[case::en("testLoginLogoutProcedure #0", "en")]
#[case::de("testLoginLogoutProcedure #1", "de")]
fn testLoginLogoutProcedure(#[case] name: &str, #[case] locale: &'static str) {
    let (login, logout) = match locale {
        "en" => ("/en/login", "/en/logout"),
        _ => ("/de/login", "/de/logout"),
    };
    let outcomes = scenario(
        CLASS,
        name,
        "localized_routes.yml",
        vec![
            get(login),
            Step::Submit(
                "login",
                php_array!["_username" => "johannes", "_password" => "test"],
            ),
            Step::FollowRedirect,
            Step::Text,
            get(logout),
            Step::FollowRedirect,
            Step::Text,
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(&outcomes[1], &format!("/{locale}/profile"));
    assert_eq!("Profile", text(&outcomes[3]));
    assert_redirect(&outcomes[4], &format!("/{locale}/"));
    assert_eq!("Homepage", text(last));
}

#[rstest]
#[case::en("testLoginFailureWithLocalizedFailurePath #0", "en")]
#[case::de("testLoginFailureWithLocalizedFailurePath #1", "de")]
fn testLoginFailureWithLocalizedFailurePath(#[case] name: &str, #[case] locale: &'static str) {
    let login = if locale == "en" {
        "/en/login"
    } else {
        "/de/login"
    };
    let outcomes = scenario(
        CLASS,
        name,
        "localized_form_failure_handler.yml",
        vec![
            get(login),
            Step::Submit(
                "login",
                php_array!["_username" => "johannes", "_password" => "foobar"],
            ),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(last, &format!("/{locale}/login"));
}

#[rstest]
#[case::en("testAccessRestrictedResource #0", "en")]
#[case::de("testAccessRestrictedResource #1", "de")]
fn testAccessRestrictedResource(#[case] name: &str, #[case] locale: &'static str) {
    let secure = if locale == "en" {
        "/en/secure/"
    } else {
        "/de/secure/"
    };
    let outcomes = scenario(CLASS, name, "localized_routes.yml", vec![get(secure)]);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(last, &format!("/{locale}/login"));
}

#[rstest]
#[case::en("testAccessRestrictedResourceWithForward #0", "en")]
#[case::de("testAccessRestrictedResourceWithForward #1", "de")]
fn testAccessRestrictedResourceWithForward(#[case] name: &str, #[case] locale: &'static str) {
    let secure = if locale == "en" {
        "/en/secure/"
    } else {
        "/de/secure/"
    };
    let outcomes = scenario(
        CLASS,
        name,
        "localized_routes_with_forward.yml",
        vec![get(secure)],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    // `$crawler->selectButton('login')`: one submit button named `login`.
    assert_eq!(1, last.content().matches("name=\"login\"").count());
}
