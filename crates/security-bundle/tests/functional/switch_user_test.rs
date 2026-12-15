//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\SwitchUserTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/SwitchUserTest.json`; the cookies' values aside).
//! The data sets of `getTestParameters()` are cases.
//!
//! Upstream: symfony/security-bundle Tests/Functional/SwitchUserTest.php

use php_value::{Value, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::form_login_test::{get, scenario};
use super::json_login_bundle;
use super::scenario::{Outcome, Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\SwitchUserTest";

/// `createAuthenticatedClient($username)`: redirects followed, the login
/// form submitted with `$username` and `test`.
fn authenticated(username: &'static str) -> Vec<Step> {
    vec![
        Step::FollowRedirects,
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
            php_value::json::decode_assoc(response.content().as_bytes(), 512, false)
                .expect("JSON content")
        );
        assert_eq!(Some("dunglas"), user(&outcomes[1]));
        assert_recorded(CLASS, "testSwitchUserStateless", &outcomes);
    });
}
