//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\SecurityTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/SecurityTest.json`; the cookies' values aside).
//! `$kernel->boot()` and `$kernel->getContainer()` of the first two tests
//! are the client's kernel and container here.
//!
//! Upstream: symfony/security-bundle Tests/Functional/SecurityTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::scenario::{Outcome, Step, assert_recorded, run_with};
use super::security_test_bundle::{self, FORCE_LOGIN_CONTROLLER, LOGOUT_CONTROLLER};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\SecurityTest";

/// `ApiAuthenticator::class`.
const API_AUTHENTICATOR: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AuthenticatorBundle\\ApiAuthenticator";

/// `$client->request('GET', $path)`.
fn get(path: &'static str) -> Step {
    Step::Request("GET", path, PhpArray::new(), PhpArray::new())
}

/// `json_decode($content, true)`.
fn decoded(outcome: &Outcome) -> Value {
    php_value::json::decode_assoc(outcome.content().as_bytes(), 512, false).expect("JSON content")
}

/// `['message' => $message]`.
fn message(message: &str) -> Value {
    Value::Array(php_array!["message" => message])
}

/// Runs the scenario `name` of the test case `test_case`.
fn scenario(
    name: &str,
    test_case: &str,
    root_config: &str,
    debug: bool,
    steps: Vec<Step>,
) -> Vec<Outcome> {
    program::declare(security_test_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(case, test_case, &[root_config], debug, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

#[test]
fn testServiceIsFunctional() {
    let outcomes = scenario(
        "testServiceIsFunctional",
        "SecurityHelper",
        "config.yml",
        false,
        vec![Step::HelperChecks(true)],
    );
    let Some(outcome) = outcomes.first() else {
        return;
    };
    // isGranted('ROLE_USER'), the same token, a FirewallConfig named main.
    assert_eq!(&Outcome::Bools(vec![true, true, true, true]), outcome);
}

#[test]
fn testUserAuthorizationChecker() {
    let outcomes = scenario(
        "testUserAuthorizationChecker",
        "SecurityHelper",
        "config.yml",
        false,
        vec![Step::HelperChecks(false)],
    );
    let Some(outcome) = outcomes.first() else {
        return;
    };
    // isGranted('ROLE_FOO'), isGranted('ROLE_BAR'), then
    // isGrantedForUser($offlineUser, 'ROLE_BAR') and 'ROLE_FOO'.
    assert_eq!(&Outcome::Bools(vec![true, false, true, false]), outcome);
}

#[rstest]
#[case::in_memory_user("testUserWillBeMarkedAsChangedIfRolesHasChanged #0", false)]
#[case::user_without_equatable("testUserWillBeMarkedAsChangedIfRolesHasChanged #1", true)]
fn testUserWillBeMarkedAsChangedIfRolesHasChanged(
    #[case] name: &str,
    #[case] without_equatable: bool,
) {
    let outcomes = scenario(
        name,
        "AbstractTokenCompareRoles",
        "config.yml",
        false,
        vec![
            Step::DisableReboot,
            Step::ArrayUser(true, without_equatable, "user1", "test", vec!["ROLE_ADMIN"]),
            Step::Request(
                "POST",
                "/login",
                php_array!["_username" => "user1", "_password" => "test"],
                PhpArray::new(),
            ),
            get("/admin"),
            Step::ArrayUser(false, without_equatable, "user1", "test", vec!["ROLE_USER"]),
            get("/admin"),
        ],
    );
    let [_, _, _, admin, _, revoked] = outcomes.as_slice() else {
        return;
    };
    // user1 has ROLE_ADMIN and can visit secure page
    assert_eq!(200, admin.status());
    // user1 has lost ROLE_ADMIN and MUST be redirected away from secure page
    assert_eq!(302, revoked.status());
}

#[rstest]
#[case::form_login("testLogin #0", "form_login")]
#[case::api_authenticator("testLogin #1", API_AUTHENTICATOR)]
fn testLogin(#[case] name: &str, #[case] authenticator: &'static str) {
    // Upstream passes `'debug' > true` (a comparison, so no option).
    let outcomes = scenario(
        name,
        "SecurityHelper",
        "config.yml",
        false,
        vec![
            Step::SetProperty(
                FORCE_LOGIN_CONTROLLER,
                "authenticator",
                Value::from(authenticator),
            ),
            get("/main/force-login"),
            Step::HelperUser,
        ],
    );
    let [_, response, user] = outcomes.as_slice() else {
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(message("Welcome @chalasr!"), decoded(response));
    assert_eq!(&Outcome::Text("chalasr".to_owned()), user);
}

#[test]
fn testLoginBetweenStatefulFirewalls() {
    let outcomes = scenario(
        "testLoginBetweenStatefulFirewalls",
        "SecurityHelper",
        "config.yml",
        false,
        vec![
            Step::LoginUser("no-role-username", "the-password", Vec::new(), "main"),
            Step::SetProperty(
                FORCE_LOGIN_CONTROLLER,
                "firewallName",
                Value::from("second"),
            ),
            get("/main/force-login"),
            get("/second/logged-in"),
            get("/main/logged-in"),
        ],
    );
    let [_, _, _, second, main] = outcomes.as_slice() else {
        return;
    };
    assert_eq!(message("Welcome back @chalasr"), decoded(second));
    assert_eq!(message("Welcome back @no-role-username"), decoded(main));
}

/// The steps of the logout tests: `loginUser(chalasr)`, then the steps
/// `before` and `GET /main/force-logout` with `parameters`, then the
/// helper's user.
fn logout(name: &str, root_config: &str, debug: bool, before: Vec<Step>, parameters: PhpArray) {
    let mut steps = vec![Step::LoginUser(
        "chalasr",
        "the-password",
        vec!["ROLE_FOO"],
        "main",
    )];
    steps.extend(before);
    steps.push(Step::Request(
        "GET",
        "/main/force-logout",
        parameters,
        PhpArray::new(),
    ));
    steps.push(Step::HelperUser);
    let outcomes = scenario(name, "SecurityHelper", root_config, debug, steps);
    let [.., response, user] = outcomes.as_slice() else {
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(&Outcome::None, user);
    assert_eq!(message("Logout successful"), decoded(response));
}

#[test]
fn testLogout() {
    logout(
        "testLogout",
        "config.yml",
        true,
        Vec::new(),
        PhpArray::new(),
    );
}

#[test]
fn testLogoutWithCsrf() {
    logout(
        "testLogoutWithCsrf",
        "config_logout_csrf.yml",
        true,
        vec![
            // put a csrf token in the storage
            Step::CsrfSet("logout", "bar"),
            Step::SetProperty(LOGOUT_CONTROLLER, "checkCsrf", Value::Bool(true)),
        ],
        php_array!["_csrf_token" => "bar"],
    );
}

#[test]
fn testLogoutBypassCsrf() {
    logout(
        "testLogoutBypassCsrf",
        "config_logout_csrf.yml",
        false,
        Vec::new(),
        PhpArray::new(),
    );
}
