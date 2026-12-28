//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\RememberMeTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/RememberMeTest.json`; the cookies' values aside).
//! `testUserChangeInvalidatesRememberMeCookie` runs its three data sets:
//! the port's `PersistentRememberMeHandler` binds the signature
//! properties, so none is skipped.
//!
//! Upstream: symfony/security-bundle Tests/Functional/RememberMeTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use rstest::rstest;
use symfony_dependency_injection::service_object::is_uninitialized_lazy_object;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::remember_me_bundle;
use super::scenario::{Outcome, Step, assert_recorded, private_service, run_with};
use super::steps::{YEAR_2037, mock_time, with};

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
    scenario_with(name, root_configs, false, steps)
}

/// [`scenario`] with the kernel's `debug` option.
fn scenario_with(name: &str, root_configs: &[&str], debug: bool, steps: Vec<Step>) -> Vec<Outcome> {
    program::declare(remember_me_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(case, "RememberMe", root_configs, debug, steps);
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

#[test]
fn testRememberMeTokenIsRefusedByTheFirewallOfAnotherUserProvider() {
    let outcomes = scenario(
        "testRememberMeTokenIsRefusedByTheFirewallOfAnotherUserProvider",
        &["two_user_providers_persistent_config.yml"],
        vec![
            login(),
            Step::JarGet("REMEMBERME"),
            Step::Expire("MOCKSESSID"),
            // the firewalls share the token provider, and the other user
            // provider has a user with the same identifier and password
            get("/admin/profile"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(302, outcomes[0].status());
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_eq!(401, last.status());
}

#[rstest]
#[case::two_firewalls_persistent_tokens("#0", "two_user_providers_firewalls_persistent_config.yml")]
#[case::two_firewalls_signature_tokens("#1", "two_user_providers_firewalls_signature_config.yml")]
#[case::one_firewall_persistent_tokens("#2", "two_user_providers_single_persistent_config.yml")]
#[case::one_firewall_signature_tokens("#3", "two_user_providers_single_signature_config.yml")]
#[case::one_firewall_another_provider_for_http_basic(
    "#4",
    "two_user_providers_http_basic_config.yml"
)]
fn testRememberMeUsesTheProviderThatAuthenticatedTheUser(
    #[case] data_set: &str,
    #[case] config: &str,
) {
    let outcomes = scenario(
        &format!("testRememberMeUsesTheProviderThatAuthenticatedTheUser {data_set}"),
        &[config],
        vec![
            login(),
            Step::JarGet("REMEMBERME"),
            Step::Expire("MOCKSESSID"),
            get("/profile"),
            Step::Expire("MOCKSESSID"),
            get("/admin/profile"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(302, outcomes[0].status());
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_eq!(200, outcomes[3].status());
    assert_ne!(200, last.status());
}

#[test]
fn testLogoutOnAnotherFirewallOfTheContextClearsCookie() {
    let outcomes = scenario(
        "testLogoutOnAnotherFirewallOfTheContextClearsCookie",
        &["shared_context_logout_config.yml"],
        vec![
            login(),
            Step::JarGet("REMEMBERME"),
            get("/admin/logout"),
            Step::JarGet("REMEMBERME"),
            get("/profile"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_eq!(302, outcomes[2].status(), "Logout unsuccessful.");
    assert_eq!(Outcome::Bool(false), outcomes[3]);
    assert_redirect(last, "/login");
}

#[test]
fn testUserChangeOnAnotherFirewallOfTheContextClearsCookie() {
    let outcomes = scenario(
        "testUserChangeOnAnotherFirewallOfTheContextClearsCookie",
        &["shared_context_clear_on_change_config.yml"],
        vec![
            login(),
            Step::JarGet("REMEMBERME"),
            Step::ChangePassword,
            get("/profile"),
            Step::JarGet("REMEMBERME"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(Outcome::Bool(true), outcomes[1]);
    assert_eq!(401, outcomes[3].status());
    assert_eq!(&Outcome::Bool(false), last);
}

#[test]
fn testStatelessRouteDoesNotUseSession() {
    let outcomes = scenario_with(
        "testStatelessRouteDoesNotUseSession",
        &["config.yml", "config_session.yml"],
        true,
        vec![
            Step::CatchExceptions(false),
            get("/stateless"),
            login(),
            get("/stateless"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!("stateless", outcomes[1].content());
    assert_eq!(302, outcomes[2].status());
    assert_eq!("stateless", last.content());
}

#[test]
fn testProfilerDoesNotTriggerLazyFirewallOnStatelessRoute() {
    let outcomes = scenario_with(
        "testProfilerDoesNotTriggerLazyFirewallOnStatelessRoute",
        &["lazy_config.yml"],
        true,
        vec![
            Step::CatchExceptions(false),
            login(),
            Step::SaveCookie("default_auth_profile_token"),
            get("/stateless"),
            Step::SameCookie("default_auth_profile_token"),
            Step::Expire("MOCKSESSID"),
            get("/stateless"),
            Step::ProfileAuthenticated,
            Step::SameCookie("default_auth_profile_token"),
            get("/profile"),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(302, outcomes[1].status());
    assert_eq!(Outcome::Bool(true), outcomes[2]);
    assert_eq!("stateless", outcomes[3].content());
    assert_eq!(Outcome::Bool(true), outcomes[4]);
    assert_eq!("stateless", outcomes[6].content());
    assert_eq!(Outcome::Bool(false), outcomes[7]);
    assert_eq!(Outcome::Bool(true), outcomes[8]);
    assert_eq!("johannes", last.content());
}

#[rstest]
#[case::session(
    "testAnonymousRequestLeavesTheDependenciesOfAuthenticatorsAndVotersUninitialized #0",
    "config_session.yml"
)]
#[case::persistent(
    "testAnonymousRequestLeavesTheDependenciesOfAuthenticatorsAndVotersUninitialized #1",
    "config_persistent.yml"
)]
fn testAnonymousRequestLeavesTheDependenciesOfAuthenticatorsAndVotersUninitialized(
    #[case] name: &str,
    #[case] root_config: &str,
) {
    // PHP reads the private properties of the authenticator and the voter;
    // the proxies that they hold are these services.
    let dependencies = with(|client| {
        let uninitialized = [
            "security.authenticator.remember_me_handler.default",
            "security.expression_language",
        ]
        .map(|id| is_uninitialized_lazy_object(&private_service(client, id)));
        Outcome::Bools(uninitialized.to_vec())
    });
    let outcomes = scenario(
        name,
        &["config.yml", root_config],
        vec![get("/profile"), dependencies],
    );
    let [response, uninitialized] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_redirect(response, "/login");
    assert_eq!(&Outcome::Bools(vec![true, true]), uninitialized);
}

#[test]
fn testRememberMeCookieExpiresWithTheClock() {
    let outcomes = scenario(
        "testRememberMeCookieExpiresWithTheClock",
        &["config.yml", "config_session.yml"],
        vec![
            mock_time(YEAR_2037),
            login(),
            Step::Expire("MOCKSESSID"),
            get("/profile"),
            // +1 year +1 day
            mock_time(YEAR_2037 + 366 * 86400),
            Step::Expire("MOCKSESSID"),
            get("/profile"),
        ],
    );
    let [_, login, _, remembered, _, _, expired] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(302, login.status());
    assert_eq!("johannes", remembered.content());
    assert_redirect(expired, "/login");
}
