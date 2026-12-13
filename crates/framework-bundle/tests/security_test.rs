//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SecurityTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Security`
//! test case (`functional_app`); `SecurityController` is
//! `functional_security_controller`. Each response is also compared with
//! PHP's (`data/functional/Security.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SecurityTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php_value::{PhpArray, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::{SharedClient, WebTestCase};
use symfony_http_kernel::program;
use symfony_security_core::user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;

use super::functional_app::{AbstractWebTestCase, data, with_test_case};
use super::functional_security_controller::security_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SecurityTest";

/// PHP's responses of the scenario `name`.
fn recorded(name: &str) -> &'static [Json] {
    data("Security").expect("recorded")["kernels"]["config.yml"]["logins"][name]
        .as_array()
        .expect("a recorded scenario")
}

/// `createClient(['test_case' => 'Security', 'root_config' => 'config.yml'])`.
fn create_client(case: &WebTestCase<AbstractWebTestCase>) -> SharedClient {
    case.create_client(
        &php_array!["test_case" => "Security", "root_config" => "config.yml"],
        &PhpArray::new(),
    )
    .expect("createClient")
}

/// `new InMemoryUser($username, 'the-password', $roles)`.
fn user(username: &str, roles: &[&str]) -> UserRef {
    Arc::new(
        InMemoryUser::new(
            Some(username),
            Some("the-password"),
            roles.iter().map(|role| (*role).to_owned()).collect(),
            true,
        )
        .expect("user"),
    )
}

/// `$client->loginUser($user, $firewallContext)` (`main` by default).
fn login_user(client: &SharedClient, user: UserRef, firewall_context: Option<&str>) {
    client
        .with_mut(|browser| {
            browser.login_user(user, firewall_context.unwrap_or("main"), PhpArray::new())
        })
        .expect("loginUser");
}

/// `$client->request('GET', $path)`, then the response as PHP's
/// recording gives it: `[path, status, content, location]`.
fn get(client: &SharedClient, path: &str) -> Json {
    client.with_mut(|browser| {
        browser
            .request("GET", path, RequestOptions::default())
            .expect("request");
        let response = browser.get_response().expect("getResponse");
        response.with(|r| {
            serde_json::json!([
                path,
                r.get_status_code(),
                r.get_content()
                    .map(|c| String::from_utf8_lossy(c.as_bytes()).into_owned()),
                r.headers()
                    .get("location", None)
                    .map(|v| v.to_string_lossy().into_owned()),
            ])
        })
    })
}

/// The response's content.
fn content(response: &Json) -> &str {
    response[2].as_str().expect("content")
}

#[rstest]
#[case::default_firewall("the-username", &["ROLE_FOO"], None, 0)]
#[case::main("the-username", &["ROLE_FOO"], Some("main"), 1)]
#[case::custom("other-username", &["ROLE_FOO"], Some("custom"), 2)]
#[case::stateless("stateless-username", &["ROLE_FOO"], Some("stateless"), 3)]
#[case::default_firewall_again("the-username", &["ROLE_FOO"], None, 0)]
#[case::no_role("no-role-username", &[], None, 4)]
fn testLoginUser(
    #[case] username: &str,
    #[case] roles: &[&str],
    #[case] firewall_context: Option<&str>,
    #[case] recording: usize,
) {
    program::declare(security_controller_program());
    let recorded = &recorded("login_user")[recording];
    // Each case keeps its var directory apart (the cases run at once).
    let name = std::thread::current()
        .name()
        .unwrap_or("testLoginUser")
        .replace("::", "-");
    with_test_case(CLASS, &name, |case| {
        let client = create_client(case);
        login_user(&client, user(username, roles), firewall_context);

        let response = get(
            &client,
            &format!("/{}/user_profile", firewall_context.unwrap_or("main")),
        );
        assert_eq!(format!("Welcome {username}!"), content(&response));
        assert_eq!(recorded[3], response);
    });
}

#[test]
fn testLoginUserMultipleRequests() {
    program::declare(security_controller_program());
    let recorded = recorded("multiple_requests");
    with_test_case(CLASS, "testLoginUserMultipleRequests", |case| {
        let client = create_client(case);
        login_user(&client, user("the-username", &["ROLE_FOO"]), None);

        let response = get(&client, "/main/user_profile");
        assert_eq!("Welcome the-username!", content(&response));
        assert_eq!(recorded[0], response);

        let response = get(&client, "/main/user_profile");
        assert_eq!("Welcome the-username!", content(&response));
        assert_eq!(recorded[1], response);
    });
}

#[test]
fn testLoginInBetweenRequests() {
    program::declare(security_controller_program());
    let recorded = recorded("in_between");
    with_test_case(CLASS, "testLoginInBetweenRequests", |case| {
        let client = create_client(case);

        let response = get(&client, "/main/user_profile");
        // isRedirect('http://localhost/login')
        assert_eq!(Some(302), response[1].as_i64());
        assert_eq!(Some("http://localhost/login"), response[3].as_str());
        assert_eq!(recorded[0], response);

        login_user(&client, user("the-username", &["ROLE_FOO"]), None);

        let response = get(&client, "/main/user_profile");
        assert_eq!("Welcome the-username!", content(&response));
        assert_eq!(recorded[1], response);
    });
}

#[test]
fn testLoginUserMultipleTimes() {
    program::declare(security_controller_program());
    let recorded = recorded("multiple_times");
    with_test_case(CLASS, "testLoginUserMultipleTimes", |case| {
        let client = create_client(case);
        login_user(&client, user("the-username", &["ROLE_FOO"]), None);

        let response = get(&client, "/main/user_profile");
        assert_eq!("Welcome the-username!", content(&response));
        assert_eq!(recorded[0], response);

        login_user(&client, user("no-role-username", &[]), None);

        let response = get(&client, "/main/user_profile");
        assert_eq!("Welcome no-role-username!", content(&response));
        assert_eq!(recorded[1], response);
    });
}
