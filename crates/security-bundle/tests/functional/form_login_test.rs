//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\FormLoginTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/FormLoginTest.json`; the cookies' values aside).
//!
//! Upstream: symfony/security-bundle Tests/Functional/FormLoginTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::form_login_bundle;
use super::scenario::{Outcome, Step, assert_recorded_masked, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\FormLoginTest";

/// `$client->request('GET', $path)`.
pub fn get(path: &'static str) -> Step {
    Step::Request("GET", path, PhpArray::new(), PhpArray::new())
}

/// The login form of `/login`, with the fields, submitted.
fn login(fields: PhpArray) -> Vec<Step> {
    vec![get("/login"), Step::Submit("login", fields)]
}

/// `johannes`'s credentials.
fn johannes() -> PhpArray {
    php_array!["_username" => "johannes", "_password" => "test"]
}

/// `assertRedirect($response, $location)`: a 302 to the absolute URL of
/// `$location`.
pub fn assert_redirect(outcome: &Outcome, location: &str) {
    assert_eq!(302, outcome.status());
    assert_eq!(
        Some(format!("http://localhost{location}").as_str()),
        outcome.location()
    );
}

/// The text of a [`Step::Text`].
fn text(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Text(text) => text,
        other => panic!("not a text: {other:?}"),
    }
}

/// Runs the scenario `name` of the `StandardFormLogin` test case.
pub fn scenario(
    class: &'static str,
    name: &str,
    root_config: &str,
    steps: Vec<Step>,
) -> Vec<Outcome> {
    scenario_masked(
        class,
        name,
        root_config,
        steps,
        std::borrow::ToOwned::to_owned,
    )
}

/// [`scenario`], with the page texts passed through `mask` before they
/// are compared with PHP's.
fn scenario_masked(
    class: &'static str,
    name: &str,
    root_config: &str,
    steps: Vec<Step>,
    mask: fn(&str) -> String,
) -> Vec<Outcome> {
    program::declare(form_login_bundle::program());
    with_test_case(class, name, |case| {
        let outcomes = run(case, "StandardFormLogin", root_config, steps);
        assert_recorded_masked(class, name, &outcomes, mask);
        outcomes
    })
    .unwrap_or_default()
}

/// `please try again in N minutes`: `N` is the ceiling of the seconds to
/// the end of the window, which depends on the clock (8 or 9 for an
/// 8-minute window), so it is masked.
fn mask_minutes(text: &str) -> String {
    const MARK: &str = "please try again in ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        let (head, tail) = rest.split_at(at + MARK.len());
        out.push_str(head);
        let digits = tail.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            out.push('N');
        }
        rest = &tail[digits..];
    }
    out.push_str(rest);
    out
}

#[rstest]
#[case::base_config("testFormLogin #0", "base_config.yml")]
#[case::routes_as_path("testFormLogin #1", "routes_as_path.yml")]
fn testFormLogin(#[case] name: &str, #[case] root_config: &str) {
    let mut steps = login(johannes());
    steps.extend([Step::FollowRedirect, Step::Text]);
    let outcomes = scenario(CLASS, name, root_config, steps);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(&outcomes[1], "/profile");
    assert!(text(last).contains("Hello johannes!"));
    assert!(text(last).contains("You're browsing to path \"/profile\"."));
}

#[rstest]
#[case::base_config("testFormLogout #0", "base_config.yml")]
#[case::routes_as_path("testFormLogout #1", "routes_as_path.yml")]
fn testFormLogout(#[case] name: &str, #[case] root_config: &str) {
    let mut steps = login(johannes());
    steps.extend([Step::FollowRedirect, Step::Text, Step::Links("Log out")]);
    let outcomes = scenario(CLASS, name, root_config, steps);
    let Some(Outcome::Texts(links)) = outcomes.last() else {
        assert!(outcomes.is_empty(), "the links: {outcomes:?}");
        return;
    };
    assert_redirect(&outcomes[1], "/profile");
    assert!(text(&outcomes[3]).contains("Hello johannes!"));
    assert!(text(&outcomes[3]).contains("You're browsing to path \"/profile\"."));
    assert_eq!(6, links.len());
    assert_eq!(links[0], links[1]);
    assert_eq!(links[2], links[3]);
    assert_eq!(links[4], links[5]);
    assert_ne!(links[0], links[2]);
    assert_ne!(links[1], links[3]);
    assert_eq!(links[0], links[4]);
    assert_eq!(links[1], links[5]);
}

#[rstest]
#[case::base_config("testFormLoginWithCustomTargetPath #0", "base_config.yml")]
#[case::routes_as_path("testFormLoginWithCustomTargetPath #1", "routes_as_path.yml")]
fn testFormLoginWithCustomTargetPath(#[case] name: &str, #[case] root_config: &str) {
    let mut fields = johannes();
    fields.insert("_target_path", "/foo".into());
    let mut steps = login(fields);
    steps.extend([Step::FollowRedirect, Step::Text]);
    let outcomes = scenario(CLASS, name, root_config, steps);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(&outcomes[1], "/foo");
    assert!(text(last).contains("Hello johannes!"));
    assert!(text(last).contains("You're browsing to path \"/foo\"."));
}

#[rstest]
#[case::base_config(
    "testFormLoginRedirectsToProtectedResourceAfterLogin #0",
    "base_config.yml"
)]
#[case::routes_as_path(
    "testFormLoginRedirectsToProtectedResourceAfterLogin #1",
    "routes_as_path.yml"
)]
fn testFormLoginRedirectsToProtectedResourceAfterLogin(
    #[case] name: &str,
    #[case] root_config: &str,
) {
    let outcomes = scenario(
        CLASS,
        name,
        root_config,
        vec![
            get("/protected_resource"),
            Step::FollowRedirect,
            Step::Submit("login", johannes()),
            Step::FollowRedirect,
            Step::Text,
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(&outcomes[0], "/login");
    assert_redirect(&outcomes[2], "/protected_resource");
    assert!(text(last).contains("Hello johannes!"));
    assert!(text(last).contains("You're browsing to path \"/protected_resource\"."));
}

#[test]
fn testLoginThrottling() {
    let attempts = [
        ("johannes", "wrong"),
        ("johannes", "also_wrong"),
        ("wrong", "wrong"),
        ("johannes", "wrong_again"),
    ];
    let mut steps = Vec::new();
    for (username, password) in attempts {
        steps.extend(login(
            php_array!["_username" => username, "_password" => password],
        ));
        steps.extend([Step::FollowRedirect, Step::Text]);
    }
    let outcomes = scenario_masked(
        CLASS,
        "testLoginThrottling",
        "login_throttling.yml",
        steps,
        mask_minutes,
    );
    if outcomes.is_empty() {
        return;
    }
    // Each attempt: the form, the submit, the redirect, the text.
    let attempt = |i: usize| text(&outcomes[i * 4 + 3]);
    assert!(
        attempt(0).contains("Invalid credentials"),
        "Invalid response on 1st attempt"
    );
    assert!(
        attempt(1).contains("Too many failed login attempts, please try again"),
        "Invalid response on 2nd attempt"
    );
    assert!(
        attempt(2).contains("Invalid credentials."),
        "Invalid response on 3rd attempt"
    );
    assert!(
        attempt(3).contains("Too many failed login attempts, please try again"),
        "Invalid response on 4th attempt"
    );
}
