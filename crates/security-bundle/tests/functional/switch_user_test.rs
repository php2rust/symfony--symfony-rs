//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\SwitchUserTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/SwitchUserTest.json`; the cookies' values aside).
//! The data sets of `getTestParameters()` are cases.
//!
//! Upstream: symfony/security-bundle Tests/Functional/SwitchUserTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::form_login_test::{get, scenario};
use super::json_login_bundle;
use super::scenario::{Outcome, Step, assert_recorded, profile_security, request, run};
use super::steps::{csrf_controller, mask_csrf, status, status_of, submit_status, with};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\SwitchUserTest";

/// `createAuthenticatedClient($username)`: redirects followed, the login
/// form submitted with `$username` and `test`.
fn authenticated(username: &'static str) -> Vec<Step> {
    vec![
        Step::FollowRedirects(true),
        get("/login"),
        Step::Submit(
            "login",
            php_array!["_username" => username, "_password" => "test"],
        ),
    ]
}

/// The user of [`Step::ProfileUser`].
fn user(outcome: &Outcome) -> Option<&str> {
    match outcome {
        Outcome::Text(user) => Some(user),
        Outcome::None => None,
        other => panic!("not a user: {other:?}"),
    }
}

#[rstest]
#[case::unauthorized_user_cannot_switch(
    "testSwitchUser unauthorized_user_cannot_switch",
    "user_cannot_switch_1",
    "/profile?_switch_user=user_cannot_switch_1",
    "user_cannot_switch_1",
    403
)]
#[case::authorized_user_can_switch(
    "testSwitchUser authorized_user_can_switch",
    "user_can_switch",
    "/profile?_switch_user=user_cannot_switch_1",
    "user_cannot_switch_1",
    200
)]
#[case::authorized_user_cannot_switch_to_non_existent(
    "testSwitchUser authorized_user_cannot_switch_to_non_existent",
    "user_can_switch",
    "/profile?_switch_user=user_does_not_exist",
    "user_can_switch",
    403
)]
#[case::authorized_user_can_switch_to_himself(
    "testSwitchUser authorized_user_can_switch_to_himself",
    "user_can_switch",
    "/profile?_switch_user=user_can_switch",
    "user_can_switch",
    200
)]
fn testSwitchUser(
    #[case] name: &str,
    #[case] original_user: &'static str,
    #[case] path: &'static str,
    #[case] expected_user: &str,
    #[case] expected_status: i64,
) {
    let mut steps = authenticated(original_user);
    steps.extend([get(path), Step::ProfileUser]);
    let outcomes = scenario(CLASS, name, "switchuser.yml", steps);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(expected_status, outcomes[3].status());
    assert_eq!(Some(expected_user), user(last));
}

#[test]
fn testSwitchedUserCanSwitchToOther() {
    let mut steps = authenticated("user_can_switch");
    steps.extend([
        get("/profile?_switch_user=user_cannot_switch_1"),
        get("/profile?_switch_user=user_cannot_switch_2"),
        Step::ProfileUser,
    ]);
    let outcomes = scenario(
        CLASS,
        "testSwitchedUserCanSwitchToOther",
        "switchuser.yml",
        steps,
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(200, outcomes[4].status());
    assert_eq!(Some("user_cannot_switch_2"), user(last));
}

#[test]
fn testSwitchedUserExit() {
    let mut steps = authenticated("user_can_switch");
    steps.extend([
        get("/profile?_switch_user=user_cannot_switch_1"),
        // `SwitchUserListener::EXIT_VALUE`.
        get("/profile?_switch_user=_exit"),
        Step::ProfileUser,
    ]);
    let outcomes = scenario(CLASS, "testSwitchedUserExit", "switchuser.yml", steps);
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(200, outcomes[4].status());
    assert_eq!(Some("user_can_switch"), user(last));
}

#[test]
fn testSwitchUserStateless() {
    program::declare(json_login_bundle::program());
    with_test_case(CLASS, "testSwitchUserStateless", |case| {
        let outcomes = run(
            case,
            "JsonLogin",
            "switchuser_stateless.yml",
            vec![
                Step::Content(
                    "POST",
                    "/chk",
                    php_array![
                        "HTTP_X_SWITCH_USER" => "dunglas",
                        "CONTENT_TYPE" => "application/json",
                    ],
                    r#"{"user": {"login": "user_can_switch", "password": "test"}}"#,
                ),
                Step::ProfileUser,
            ],
        );
        let response = &outcomes[0];
        assert_eq!(200, response.status());
        assert_eq!(
            Value::Array(php_array!["message" => "Welcome @dunglas!"]),
            php2rs_compatibility_tools::value::json::decode_assoc(
                response.content().as_bytes(),
                512,
                false
            )
            .expect("JSON content")
        );
        assert_eq!(Some("dunglas"), user(&outcomes[1]));
        assert_recorded(CLASS, "testSwitchUserStateless", &outcomes);
    });
}

/// `createAuthenticatedClient('user_can_switch', ['root_config' =>
/// $rootConfig])`, then `steps`: their outcomes.
fn switch_user(name: &str, root_config: &str, steps: Vec<Step>) -> Vec<Outcome> {
    let mut all = authenticated("user_can_switch");
    let login = all.len();
    all.extend(steps);
    let mut outcomes = scenario(CLASS, name, root_config, all);
    outcomes.drain(..login.min(outcomes.len()));
    outcomes
}

/// `['_switch_user' => 'user_cannot_switch_1']`.
fn target() -> PhpArray {
    php_array!["_switch_user" => "user_cannot_switch_1"]
}

/// The security collector's `getImpersonationExitPath()`.
fn exit_path(client: &SharedClient) -> String {
    match profile_security(client, |security| {
        Outcome::Text(security.get_impersonation_exit_path().expect("a path"))
    }) {
        Outcome::Text(path) => path,
        other => panic!("not a path: {other:?}"),
    }
}

/// The last two outcomes are the status and the profile's user.
fn assert_status_and_user(outcomes: &[Outcome], code: i64, expected: &str) {
    let [.., status, last] = outcomes else {
        return;
    };
    assert_eq!(&Outcome::Int(code), status);
    assert_eq!(Some(expected), user(last));
}

#[test]
fn testSwitchUserViaPostOnlyRouteRejectsGet() {
    // the route is POST-only, so routing rejects a GET before it reaches
    // the switch-user listener
    let outcomes = switch_user(
        "testSwitchUserViaPostOnlyRouteRejectsGet",
        "switchuser_path.yml",
        vec![status(
            "GET",
            "/switch-user?_switch_user=user_cannot_switch_1",
            PhpArray::new(),
        )],
    );
    let [status] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Int(405), status);
}

#[test]
fn testSwitchUserViaPostOnlyRoute() {
    let outcomes = switch_user(
        "testSwitchUserViaPostOnlyRoute",
        "switchuser_path.yml",
        vec![status("POST", "/switch-user", target()), Step::ProfileUser],
    );
    assert_status_and_user(&outcomes, 200, "user_cannot_switch_1");
}

#[test]
fn testSwitchUserViaPathWithoutCsrfTokenIsDenied() {
    let outcomes = switch_user(
        "testSwitchUserViaPathWithoutCsrfTokenIsDenied",
        "switchuser_csrf.yml",
        vec![status("POST", "/switch-user", target()), Step::ProfileUser],
    );
    assert_status_and_user(&outcomes, 403, "user_can_switch");
}

#[test]
fn testSwitchUserViaPathWithValidCsrfToken() {
    // a form with a valid session-bound CSRF token
    let outcomes = switch_user(
        "testSwitchUserViaPathWithValidCsrfToken",
        "switchuser_csrf.yml",
        vec![
            status("GET", "/impersonation-form", PhpArray::new()),
            submit_status("switch", target()),
            Step::ProfileUser,
        ],
    );
    assert_status_and_user(&outcomes, 200, "user_cannot_switch_1");
}

#[test]
fn testExitImpersonationPathTargetsTheConfiguredPath() {
    let mut parameters = target();
    parameters.insert("_target_path", Value::from("/profile"));
    let outcomes = switch_user(
        "testExitImpersonationPathTargetsTheConfiguredPath",
        "switchuser_path.yml",
        vec![
            status("POST", "/switch-user", parameters),
            with(|client| Outcome::Text(exit_path(client))),
        ],
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(
        &Outcome::Text("/switch-user?_switch_user=_exit&_target_path=%2Fprofile".to_owned()),
        last
    );
}

#[test]
fn testExitImpersonationPathCarriesACsrfToken() {
    let outcomes = switch_user(
        "testExitImpersonationPathCarriesACsrfToken",
        "switchuser_csrf.yml",
        vec![
            status("GET", "/impersonation-form", PhpArray::new()),
            submit_status("switch", target()),
            with(|client| Outcome::Text(mask_csrf(&exit_path(client)))),
            // the route is POST-only
            with(|client| {
                let path = exit_path(client);
                status_of(&request(client, "POST", &path, RequestOptions::default()))
            }),
            Step::ProfileUser,
        ],
    );
    let [_, _, path, ..] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(
        &Outcome::Text(
            "/switch-user?_switch_user=_exit&_csrf_token=TOKEN&_target_path=%2F".to_owned()
        ),
        path
    );
    assert_status_and_user(&outcomes, 200, "user_can_switch");
}

/// The path of `/impersonation-link`, requested with POST: the status.
fn follow_impersonation_link(client: &SharedClient) -> Outcome {
    let page = request(
        client,
        "GET",
        "/impersonation-link",
        RequestOptions::default(),
    );
    let path = page.content().trim().to_owned();
    status_of(&request(client, "POST", &path, RequestOptions::default()))
}

#[test]
fn testImpersonationPathCarriesACsrfToken() {
    let outcomes = switch_user(
        "testImpersonationPathCarriesACsrfToken",
        "switchuser_csrf.yml",
        vec![with(follow_impersonation_link), Step::ProfileUser],
    );
    assert_status_and_user(&outcomes, 200, "user_cannot_switch_1");
}

#[test]
fn testImpersonationPathCarriesATokenOfTheCsrfTokenManagerOfTheFirewall() {
    let outcomes = switch_user(
        "testImpersonationPathCarriesATokenOfTheCsrfTokenManagerOfTheFirewall",
        "switchuser_csrf_custom_manager.yml",
        vec![with(follow_impersonation_link), Step::ProfileUser],
    );
    assert_status_and_user(&outcomes, 200, "user_cannot_switch_1");
}

#[test]
fn testTheImpersonationFormHelperBuildsAFormTheListenerAccepts() {
    let outcomes = switch_user(
        "testTheImpersonationFormHelperBuildsAFormTheListenerAccepts",
        "switchuser_csrf_custom_manager.yml",
        vec![
            status("GET", "/impersonation-form-helper", PhpArray::new()),
            submit_status("switch", PhpArray::new()),
            Step::ProfileUser,
        ],
    );
    assert_status_and_user(&outcomes, 200, "user_cannot_switch_1");
}

#[test]
fn testTheExitFormHelperBuildsAFormTheListenerAccepts() {
    let outcomes = switch_user(
        "testTheExitFormHelperBuildsAFormTheListenerAccepts",
        "switchuser_csrf_custom_manager.yml",
        vec![
            status("GET", "/impersonation-form-helper", PhpArray::new()),
            submit_status("switch", PhpArray::new()),
            submit_status("exit", PhpArray::new()),
            Step::ProfileUser,
        ],
    );
    assert_status_and_user(&outcomes, 200, "user_can_switch");
}

#[test]
fn testTheImpersonationButtonsPostFormsTheListenerAccepts() {
    let exit_buttons = with(|client| {
        let buttons = client.with(|browser| {
            browser
                .get_crawler()
                .expect("getCrawler")
                .select_button("Exit impersonation")
                .count()
        });
        Outcome::Int(i64::try_from(buttons).expect("a count"))
    });
    let outcomes = switch_user(
        "testTheImpersonationButtonsPostFormsTheListenerAccepts",
        "switchuser_csrf_custom_manager.yml",
        vec![
            status("GET", "/impersonation-button", PhpArray::new()),
            exit_buttons,
            csrf_controller(),
            submit_status("Impersonate", PhpArray::new()),
            Step::ProfileUser,
            submit_status("Exit impersonation", PhpArray::new()),
            Step::ProfileUser,
        ],
    );
    let [_, buttons, controller, _, switched, ..] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Int(0), buttons);
    assert_eq!(&Outcome::Text("csrf-protection".to_owned()), controller);
    assert_eq!(Some("user_cannot_switch_1"), user(switched));
    assert_status_and_user(&outcomes, 200, "user_can_switch");
}
