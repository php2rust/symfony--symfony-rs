//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\LoginLinkAuthenticationTest.php.
//!
//! The steps are also compared with PHP's
//! (`data/functional/LoginLinkAuthenticationTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/LoginLinkAuthenticationTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::remember_me_bundle;
use super::scenario::{Outcome, Step, assert_recorded, run_with};
use super::steps::{YEAR_2037, mock_time};

const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LoginLinkAuthenticationTest";

#[test]
fn testLoginLinkSuccess() {
    with_test_case(CLASS, "testLoginLinkSuccess", |case| {
        let outcomes = run_with(
            case,
            "LoginLink",
            &["config.yml"],
            true,
            vec![
                Step::LoginLink("/get-login-link", "weaverryan", "foo"),
                Step::RequestLink,
                Step::RequestLink,
                Step::RequestLink,
            ],
        );
        let Outcome::Bools(contains) = &outcomes[0] else {
            panic!("createLoginLink(): {:?}", outcomes[0]);
        };
        assert_eq!(&vec![true, true, true], contains);
        assert_eq!(200, outcomes[1].status());
        let content = php2rs_compatibility_tools::value::json::decode_assoc(
            outcomes[1].content().as_bytes(),
            512,
            false,
        )
        .expect("JSON content");
        assert_eq!(
            Value::Array(php_array!["message" => "Welcome weaverryan!"]),
            content
        );
        assert_eq!(200, outcomes[2].status());
        assert_eq!(
            302,
            outcomes[3].status(),
            "Should redirect with an error because max uses are only 2"
        );
        assert_recorded(CLASS, "testLoginLinkSuccess", &outcomes);
    });
}

/// `createLoginLink()`.
const LOGIN_LINK: Step = Step::CreateLoginLink("/get-login-link", "weaverryan", "foo");

/// Runs the scenario `name` on `remember_me.yml`.
fn remember_me_scenario(name: &str, steps: Vec<Step>) -> Vec<Outcome> {
    program::declare(remember_me_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(case, "LoginLink", &["remember_me.yml"], false, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

#[test]
fn testLoginLinkIsNotAcceptedAsRememberMeCookie() {
    let outcomes = remember_me_scenario(
        "testLoginLinkIsNotAcceptedAsRememberMeCookie",
        vec![
            LOGIN_LINK,
            Step::LinkAsCookie("REMEMBERME"),
            Step::Request("GET", "/profile", PhpArray::new(), PhpArray::new()),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(401, last.status());
}

#[test]
fn testRememberMeCookieIsNotAcceptedAsLoginLink() {
    let outcomes = remember_me_scenario(
        "testRememberMeCookieIsNotAcceptedAsLoginLink",
        vec![
            LOGIN_LINK,
            Step::RequestLink,
            Step::JarGet("REMEMBERME"),
            Step::CookieAsLink("REMEMBERME", "/login-link-check"),
            Step::Request("GET", "/account", PhpArray::new(), PhpArray::new()),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(Outcome::Bool(true), outcomes[2]);
    assert_eq!(401, last.status());
}

#[test]
fn testLoginLinkIsNotAcceptedByTheFirewallOfAnotherUserProvider() {
    let name = "testLoginLinkIsNotAcceptedByTheFirewallOfAnotherUserProvider";
    program::declare(remember_me_bundle::program());
    with_test_case(CLASS, name, |case| {
        let account = || Step::Request("GET", "/admin/account", PhpArray::new(), PhpArray::new());
        let outcomes = run_with(
            case,
            "LoginLink",
            &["two_user_providers.yml"],
            false,
            vec![
                Step::LoginLink("/get-login-link", "weaverryan", "foo"),
                Step::RequestLinkAt("/admin/login-link-check"),
                account(),
                Step::LoginLink("/admin/get-login-link", "weaverryan", "foo"),
                Step::RequestLink,
                account(),
            ],
        );
        assert_eq!(401, outcomes[2].status());
        assert_eq!(200, outcomes[5].status());
        assert_eq!("weaverryan", outcomes[5].content());
        assert_recorded(CLASS, name, &outcomes);
    });
}

#[test]
fn testLoginLinkExpiresWithTheClock() {
    let name = "testLoginLinkExpiresWithTheClock";
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(
            case,
            "LoginLink",
            &["config.yml"],
            false,
            vec![
                mock_time(YEAR_2037),
                Step::LoginLink("/get-login-link", "weaverryan", "foo"),
                Step::RequestLink,
                mock_time(YEAR_2037 + 11 * 60),
                Step::RequestLink,
            ],
        );
        assert_eq!(200, outcomes[2].status());
        assert_eq!(302, outcomes[4].status());
        assert_recorded(CLASS, name, &outcomes);
    });
}

#[test]
fn testUsedLoginLinksAreForgottenWhenTheKernelIsShutDown() {
    let name = "testUsedLoginLinksAreForgottenWhenTheKernelIsShutDown";
    with_test_case(CLASS, name, |case| {
        let link = || Step::LoginLink("/get-login-link", "weaverryan", "foo");
        let outcomes = run_with(
            case,
            "LoginLink",
            &["config.yml"],
            false,
            vec![
                mock_time(YEAR_2037),
                link(),
                Step::RequestLink,
                Step::RequestLink,
                Step::NewClient(PhpArray::new()),
                link(),
                Step::RequestLink,
            ],
        );
        // The time stands still, so the second link is the first one: it
        // is used up unless the kernel's shutdown forgets the uses.
        assert_eq!(200, outcomes[2].status());
        assert_eq!(200, outcomes[3].status());
        assert_eq!(200, outcomes[6].status());
        assert_recorded(CLASS, name, &outcomes);
    });
}
