//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\CsrfFormLoginTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/CsrfFormLoginTest.json`; the cookies' values and the
//! CSRF tokens, which are random, aside). The data sets of
//! `provideClientOptions()` are cases.
//!
//! `callInRequestContext()` runs its callable in a `kernel.request`
//! listener of a request to `/not-existent`: the firewall's access control
//! redirects that request first, so the callable (and its assertion) does
//! not run, in PHP as here ([`Step::CsrfHas`] gives `null`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/CsrfFormLoginTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::csrf_form_login_bundle;
use super::form_login_test::{assert_redirect, get};
use super::scenario::{Outcome, Step, assert_recorded_masked, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\CsrfFormLoginTest";

/// `johannes`'s credentials in the `user_login` form, with `extra`.
fn credentials(extra: &PhpArray) -> PhpArray {
    let mut fields = php_array![
        "user_login[username]" => "johannes",
        "user_login[password]" => "test",
    ];
    for (key, value) in extra.iter() {
        fields.insert(key.clone(), value.clone());
    }
    fields
}

/// The login form of `/login`, with the fields, submitted.
fn login(fields: PhpArray) -> Vec<Step> {
    vec![get("/login"), Step::Submit("login", fields)]
}

/// The text after `marker` up to `end` (one of its bytes) replaced by
/// `TOKEN`.
fn mask_after(text: &str, marker: &str, end: &[char]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(marker) {
        let (head, tail) = rest.split_at(at + marker.len());
        out.push_str(head);
        let len = tail.find(end).unwrap_or(tail.len());
        out.push_str("TOKEN");
        rest = &tail[len..];
    }
    out.push_str(rest);
    out
}

/// The CSRF tokens of the login form and of the logout links masked.
fn mask_tokens(text: &str) -> String {
    let text = mask_after(text, "data-controller=\"csrf-protection\" value=\"", &['"']);
    mask_after(&text, "_csrf_token=", &['"', '&'])
}

/// Runs the scenario `name` of the `CsrfFormLogin` test case.
fn scenario(name: &str, root_config: &str, steps: Vec<Step>) -> Vec<Outcome> {
    program::declare(csrf_form_login_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "CsrfFormLogin", root_config, steps);
        assert_recorded_masked(CLASS, name, &outcomes, mask_tokens);
        outcomes
    })
    .unwrap_or_default()
}

/// The text of a [`Step::Text`].
fn text(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Text(text) => text,
        other => panic!("not a text: {other:?}"),
    }
}

#[rstest]
#[case::config("testFormLoginAndLogoutWithCsrfTokens #0", "config.yml")]
#[case::routes_as_path("testFormLoginAndLogoutWithCsrfTokens #1", "routes_as_path.yml")]
fn testFormLoginAndLogoutWithCsrfTokens(#[case] name: &str, #[case] root_config: &str) {
    let mut steps = vec![Step::CsrfSet("foo", "bar")];
    steps.extend(login(credentials(&PhpArray::new())));
    steps.extend([
        Step::FollowRedirect,
        Step::Text,
        Step::Links("Log out"),
        Step::Click("Log out", 0),
        Step::CsrfHas("foo"),
    ]);
    let outcomes = scenario(name, root_config, steps);
    if outcomes.is_empty() {
        return;
    }
    assert_redirect(&outcomes[2], "/profile");
    let page = text(&outcomes[4]);
    assert!(page.contains("Hello johannes!"));
    assert!(page.contains("You're browsing to path \"/profile\"."));
    let Outcome::Texts(links) = &outcomes[5] else {
        panic!("not links: {:?}", outcomes[5]);
    };
    assert_eq!(2, links.len());
    assert!(links[0].contains("_csrf_token="));
    assert_redirect(&outcomes[6], "/");
    assert_eq!(Outcome::None, outcomes[7]);
}

#[rstest]
#[case::config("testFormLoginWithInvalidCsrfToken #0", "config.yml")]
#[case::routes_as_path("testFormLoginWithInvalidCsrfToken #1", "routes_as_path.yml")]
fn testFormLoginWithInvalidCsrfToken(#[case] name: &str, #[case] root_config: &str) {
    let mut steps = vec![Step::CsrfSet("foo", "bar")];
    steps.extend(login(credentials(&php_array!["user_login[_token]" => ""])));
    steps.extend([Step::FollowRedirect, Step::Text, Step::CsrfHas("foo")]);
    let outcomes = scenario(name, root_config, steps);
    if outcomes.is_empty() {
        return;
    }
    assert_redirect(&outcomes[2], "/login");
    assert!(text(&outcomes[4]).contains("Invalid CSRF token."));
    assert_eq!(Outcome::None, outcomes[5]);
}

#[rstest]
#[case::config("testFormLoginWithCustomTargetPath #0", "config.yml")]
#[case::routes_as_path("testFormLoginWithCustomTargetPath #1", "routes_as_path.yml")]
fn testFormLoginWithCustomTargetPath(#[case] name: &str, #[case] root_config: &str) {
    let mut steps = login(credentials(
        &php_array!["user_login[_target_path]" => "/foo"],
    ));
    steps.extend([Step::FollowRedirect, Step::Text]);
    let outcomes = scenario(name, root_config, steps);
    if outcomes.is_empty() {
        return;
    }
    assert_redirect(&outcomes[1], "/foo");
    let page = text(&outcomes[3]);
    assert!(page.contains("Hello johannes!"));
    assert!(page.contains("You're browsing to path \"/foo\"."));
}

#[rstest]
#[case::config("testFormLoginRedirectsToProtectedResourceAfterLogin #0", "config.yml")]
#[case::routes_as_path(
    "testFormLoginRedirectsToProtectedResourceAfterLogin #1",
    "routes_as_path.yml"
)]
fn testFormLoginRedirectsToProtectedResourceAfterLogin(
    #[case] name: &str,
    #[case] root_config: &str,
) {
    let steps = vec![
        get("/protected-resource"),
        Step::FollowRedirect,
        Step::Submit("login", credentials(&PhpArray::new())),
        Step::FollowRedirect,
        Step::Text,
    ];
    let outcomes = scenario(name, root_config, steps);
    if outcomes.is_empty() {
        return;
    }
    assert_redirect(&outcomes[0], "/login");
    assert_redirect(&outcomes[2], "/protected-resource");
    let page = text(&outcomes[4]);
    assert!(page.contains("Hello johannes!"));
    assert!(page.contains("You're browsing to path \"/protected-resource\"."));
}
