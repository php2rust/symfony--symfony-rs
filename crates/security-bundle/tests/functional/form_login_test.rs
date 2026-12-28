//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\FormLoginTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/FormLoginTest.json`; the cookies' values aside).
//!
//! Upstream: symfony/security-bundle Tests/Functional/FormLoginTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_event_dispatcher::dependency_injection::callable_of;
use symfony_http_kernel::program;
use symfony_security_core::authentication::authentication_method;
use symfony_security_core::authorization::authorization_checker::authorization_checker_of;

use super::app::with_test_case;
use super::form_login_bundle;
use super::form_login_bundle::RateLimitExceededCollector;
use super::scenario::{Outcome, Step, assert_recorded_masked, private_service, run, run_with};
use super::steps::{
    form_value, login_user, mask_csrf, service, session_get, set_time, token, token_class, with,
};
use super::tokens::time;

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
    scenario_masked(class, name, root_config, steps, mask_csrf)
}

/// [`scenario`] on several root configs.
fn scenario_configs(name: &str, root_configs: &[&str], steps: Vec<Step>) -> Vec<Outcome> {
    program::declare(form_login_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run_with(case, "StandardFormLogin", root_configs, false, steps);
        assert_recorded_masked(CLASS, name, &outcomes, mask_csrf);
        outcomes
    })
    .unwrap_or_default()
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

#[test]
fn testAuthenticationTimeIsRecordedAndSurvivesTheSession() {
    let mut steps = login(johannes());
    steps.push(Step::FollowRedirect);
    // a second request, so the token is the one restored from the session
    steps.push(get("/profile"));
    steps.push(with(|client| {
        let proofs = token(client)
            .expect("a token")
            .get_authentication_proofs()
            .expect("the proofs");
        let password = proofs
            .get(&Key::from(authentication_method::PASSWORD))
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
        let recently = || {
            let checker = private_service(client, "security.authorization_checker");
            authorization_checker_of(&checker)
                .expect("an authorization checker")
                .is_granted(
                    &Value::from("IS_AUTHENTICATED_RECENTLY"),
                    &Value::Null,
                    None,
                )
                .expect("isGranted")
        };
        let now = recently();
        // The trust resolver has the clock service: PHP reads its private
        // property, here the mocked time of that clock is seen.
        set_time(Some(time() + 2 * 86400));
        let later = recently();
        set_time(None);
        Outcome::Bools(vec![password >= time() - 60, now, !later])
    }));
    let outcomes = scenario(
        CLASS,
        "testAuthenticationTimeIsRecordedAndSurvivesTheSession",
        "base_config.yml",
        steps,
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(&Outcome::Bools(vec![true, true, true]), last);
}

/// A login without an authentication proof (nothing says when the user
/// last proved the credentials), then `/protected_resource`.
fn outdated() -> Vec<Step> {
    vec![
        login_user("johannes", Some("test"), "default", PhpArray::new()),
        get("/protected_resource"),
    ]
}

/// `SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE` of the
/// session.
fn re_authentication_attribute() -> Step {
    session_get("_security.re_authentication_attribute")
}

#[test]
fn testAnOutdatedAuthenticationStartsAReAuthenticationOnTheLoginForm() {
    let mut steps = outdated();
    steps.extend([
        re_authentication_attribute(),
        session_get("_security.default.target_path"),
        Step::FollowRedirect,
        form_value("login", "_username"),
    ]);
    let outcomes = scenario(
        CLASS,
        "testAnOutdatedAuthenticationStartsAReAuthenticationOnTheLoginForm",
        "re_authentication.yml",
        steps,
    );
    let [_, denied, attribute, target_path, _, username] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_redirect(denied, "/login");
    assert_eq!("IS_AUTHENTICATED_RECENTLY", text(attribute));
    assert_eq!("http://localhost/protected_resource", text(target_path));
    // the form only has the password left to ask for
    assert_eq!("johannes", text(username));
}

#[test]
fn testAReAuthenticationSendsTheUserBackToTheDeniedResource() {
    let mut steps = outdated();
    steps.extend([
        Step::FollowRedirect,
        Step::Submit("login", johannes()),
        Step::FollowRedirect,
        re_authentication_attribute(),
    ]);
    let outcomes = scenario(
        CLASS,
        "testAReAuthenticationSendsTheUserBackToTheDeniedResource",
        "re_authentication.yml",
        steps,
    );
    let [_, _, _, login, resource, attribute] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_redirect(login, "/protected_resource");
    assert_eq!(200, resource.status());
    assert_eq!(&Outcome::None, attribute);
}

#[test]
fn testTheTargetPathOfTheLoginFormWinsOverTheDeniedResource() {
    let mut fields = johannes();
    fields.insert("_target_path", Value::from("/profile"));
    let mut steps = outdated();
    steps.extend([Step::FollowRedirect, Step::Submit("login", fields)]);
    let outcomes = scenario(
        CLASS,
        "testTheTargetPathOfTheLoginFormWinsOverTheDeniedResource",
        "re_authentication.yml",
        steps,
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_redirect(last, "/profile");
}

#[rstest]
#[case::fully(
    "testARememberedUserConfirmsTheirPasswordToReachADeniedResource fully",
    "/profile",
    "IS_AUTHENTICATED_FULLY"
)]
#[case::recently(
    "testARememberedUserConfirmsTheirPasswordToReachADeniedResource recently",
    "/protected_resource",
    "IS_AUTHENTICATED_RECENTLY"
)]
fn testARememberedUserConfirmsTheirPasswordToReachADeniedResource(
    #[case] name: &str,
    #[case] path: &'static str,
    #[case] attribute: &str,
) {
    let mut steps = login(johannes());
    steps.extend([
        Step::Expire("MOCKSESSID"),
        get(path),
        token_class(),
        re_authentication_attribute(),
        Step::FollowRedirect,
        form_value("login", "_username"),
        Step::Submit("login", php_array!["_password" => "test"]),
        Step::FollowRedirect,
        token_class(),
    ]);
    let outcomes = scenario_configs(name, &["re_authentication.yml", "remember_me.yml"], steps);
    let [
        _,
        _,
        _,
        denied,
        remembered,
        required,
        _,
        username,
        confirmed,
        resource,
        class,
    ] = outcomes.as_slice()
    else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_redirect(denied, "/login");
    assert_eq!(
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\RememberMeToken",
        text(remembered)
    );
    assert_eq!(attribute, text(required));
    assert_eq!("johannes", text(username));
    assert_redirect(confirmed, path);
    assert_eq!(200, resource.status());
    assert_eq!(
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken",
        text(class)
    );
}

#[test]
fn testLoginThrottlingDispatchesRateLimitExceededEvent() {
    let mut steps = Vec::new();
    for password in ["wrong", "also_wrong"] {
        steps.extend(login(
            php_array!["_username" => "johannes", "_password" => password],
        ));
    }
    steps.push(with(|client| {
        let collector = service(client, "app.rate_limit_exceeded_collector");
        let collector = callable_of(&collector).expect("the collector");
        let events = collector
            .downcast_ref::<RateLimitExceededCollector>()
            .expect("the collector")
            .events();
        let (limiter, key, accepted) = events.first().expect("an event");
        Outcome::Texts(vec![
            events.len().to_string(),
            limiter.clone().unwrap_or_default(),
            key.clone().unwrap_or_else(|| "NULL".to_owned()),
            accepted.to_string(),
        ])
    }));
    let outcomes = scenario(
        CLASS,
        "testLoginThrottlingDispatchesRateLimitExceededEvent",
        "login_throttling.yml",
        steps,
    );
    let Some(last) = outcomes.last() else {
        return;
    };
    assert_eq!(
        &Outcome::Texts(vec![
            "1".to_owned(),
            "security.login_throttling.default.limiter".to_owned(),
            "NULL".to_owned(),
            "false".to_owned(),
        ]),
        last
    );
}
