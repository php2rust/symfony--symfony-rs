//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\LogoutTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/LogoutTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/LogoutTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::test::SharedClient;

use super::app::with_test_case;
use super::bundles::FixedCsrfTokenManager;
use super::form_login_test::{get, scenario};
use super::scenario::{
    Outcome, Step, assert_recorded, private_service, profile_security, request, run,
};
use super::steps::{csrf_controller, status, with};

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

#[test]
fn testCookieClearingOnLogoutWithoutTarget() {
    let name = "testCookieClearingOnLogoutWithoutTarget";
    with_test_case(CLASS, name, |case| {
        let outcomes = run(
            case,
            "Logout",
            "config_without_target.yml",
            vec![
                Step::Cookie("flavor", "chocolate", 86400, None, "localhost"),
                login(),
                get("/logout-without-target"),
                Step::Header("Clear-Site-Data"),
                Step::JarGet("flavor"),
            ],
        );
        assert_redirect(&outcomes[2], "/logged-out");
        assert_eq!(Outcome::Text("\"cookies\"".to_owned()), outcomes[3]);
        assert_eq!(Outcome::Bool(false), outcomes[4]);
        assert_recorded(CLASS, name, &outcomes);
    });
}

/// `static::getContainer()->get('security.csrf.token_manager')
/// ->getToken('logout')->getValue()`: what `csrf_token('logout')` gives in
/// a template.
fn logout_token(client: &SharedClient) -> Outcome {
    let manager = private_service(client, "security.csrf.token_manager");
    let manager =
        symfony_security_csrf::values::token_manager_of(&manager).expect("a token manager");
    Outcome::Text(
        manager
            .get_token("logout")
            .expect("getToken")
            .get_value()
            .to_owned(),
    )
}

/// The logout token is the one of the firewall's token manager.
fn assert_custom_token_manager(name: &str, root_config: &str) {
    with_test_case(CLASS, name, |case| {
        let outcomes = run(
            case,
            "Logout",
            root_config,
            vec![
                login(),
                with(logout_token),
                get("/logout?_csrf_token=a-token-no-other-manager-mints"),
            ],
        );
        assert_eq!(
            Outcome::Text(FixedCsrfTokenManager::VALUE.to_owned()),
            outcomes[1]
        );
        assert_redirect(&outcomes[2], "/");
        assert_recorded(CLASS, name, &outcomes);
    });
}

#[test]
fn testTheCsrfTokenManagerOfTheFirewallMintsTheLogoutToken() {
    assert_custom_token_manager(
        "testTheCsrfTokenManagerOfTheFirewallMintsTheLogoutToken",
        "config_csrf_custom_manager.yml",
    );
}

#[test]
fn testTheCsrfTokenManagerOfTheFirewallWinsOverStatelessTokenIds() {
    assert_custom_token_manager(
        "testTheCsrfTokenManagerOfTheFirewallWinsOverStatelessTokenIds",
        "config_csrf_custom_manager_stateless.yml",
    );
}

/// `createAuthenticatedClient()`, then `steps`: their outcomes.
fn authenticated(name: &str, steps: Vec<Step>) -> Vec<Outcome> {
    let mut all = vec![
        Step::FollowRedirects(true),
        get("/login"),
        Step::Submit(
            "login",
            php_array!["_username" => "johannes", "_password" => "test"],
        ),
        Step::FollowRedirects(false),
    ];
    let login = all.len();
    all.extend(steps);
    let mut outcomes = scenario(CLASS, name, "logout_csrf.yml", all);
    outcomes.drain(..login.min(outcomes.len()));
    outcomes
}

#[test]
fn testTheLogoutFormHelperBuildsAFormTheListenerAccepts() {
    let outcomes = authenticated(
        "testTheLogoutFormHelperBuildsAFormTheListenerAccepts",
        vec![
            status("GET", "/logout-form", PhpArray::new()),
            Step::Submit("logout", PhpArray::new()),
        ],
    );
    let [_, response] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_redirect(response, "/");
}

#[test]
fn testTheLogoutButtonPostsAFormTheListenerAccepts() {
    let outcomes = authenticated(
        "testTheLogoutButtonPostsAFormTheListenerAccepts",
        vec![
            status("GET", "/logout-button", PhpArray::new()),
            csrf_controller(),
            Step::Submit("Log out", PhpArray::new()),
        ],
    );
    let [_, controller, response] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Text("csrf-protection".to_owned()), controller);
    assert_redirect(response, "/");
}

/// `$this->assertResponseStatusCodeSame($status)` after a request to
/// `/logout`.
fn assert_logout_status(name: &str, method: &'static str, code: i64) {
    let outcomes = authenticated(name, vec![status(method, "/logout", PhpArray::new())]);
    let [status] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Int(code), status);
}

#[test]
fn testLoggingOutWithoutTheTokenTheFormCarriesIsDenied() {
    assert_logout_status(
        "testLoggingOutWithoutTheTokenTheFormCarriesIsDenied",
        "POST",
        403,
    );
}

#[test]
fn testTheLogoutPathCannotBeFollowedAsALinkWhenTheRouteIsPostOnly() {
    assert_logout_status(
        "testTheLogoutPathCannotBeFollowedAsALinkWhenTheRouteIsPostOnly",
        "GET",
        405,
    );
}

/// The profiler's logout form of `/profile`, submitted: its action,
/// `csrf_field_attr` as JSON, the names of its fields, then the status
/// and the location of the response.
fn profiled_logout_form(client: &SharedClient) -> Outcome {
    request(client, "GET", "/profile", RequestOptions::default());
    let form = std::cell::RefCell::new(PhpArray::new());
    profile_security(client, |security| {
        *form.borrow_mut() = security.get_logout_form().expect("a logout form");
        Outcome::None
    });
    let form = form.into_inner();
    let part = |name: &str| form.get(&Key::from(name)).cloned().unwrap_or_default();
    let action = part("action")
        .to_php_string()
        .expect("an action")
        .to_string_lossy()
        .into_owned();
    let Value::Array(fields) = part("fields") else {
        panic!("no fields");
    };
    let names: Vec<String> = fields
        .keys()
        .map(|name| String::from_utf8_lossy(&name.bytes()).into_owned())
        .collect();
    let attributes =
        php2rs_compatibility_tools::value::json::encode(&part("csrf_field_attr"), 0, 512)
            .expect("JSON")
            .json
            .expect("JSON");
    let response = request(
        client,
        "POST",
        &action,
        RequestOptions {
            parameters: fields,
            ..RequestOptions::default()
        },
    );
    Outcome::Texts(vec![
        action,
        attributes,
        names.join(","),
        response.status().to_string(),
        response.location().unwrap_or_default().to_owned(),
    ])
}

#[test]
fn testTheProfilerCollectsALogoutFormTheListenerAcceptsWhenTheRouteIsPostOnly() {
    let outcomes = authenticated(
        "testTheProfilerCollectsALogoutFormTheListenerAcceptsWhenTheRouteIsPostOnly",
        vec![with(profiled_logout_form)],
    );
    let [Outcome::Texts(form)] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!("/logout", form[0]);
    assert_eq!("{\"data-controller\":\"csrf-protection\"}", form[1]);
    assert_eq!("302", form[3]);
    assert_eq!("http://localhost/", form[4]);
}
