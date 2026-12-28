//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SecurityTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Security`
//! test case (`functional_app`); `SecurityController` is
//! `functional_security_controller`. Each response is also compared with
//! PHP's (`data/functional/Security.json`). The two user classes the test
//! file declares are [`TestUser`]; `\SplFileInfo` is a stand-in.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SecurityTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use php2rs_rustfony_framework_bundle::test::{SharedClient, WebTestCase};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_browser_kit::Error;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_http_kernel::program;
use symfony_security_core::user::InMemoryUser;
use symfony_security_core::user::user_interface::{USER_INTERFACE, UserInterface, UserRef};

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

/// An `\SplFileInfo`: `serialize()` refuses it.
#[derive(Debug)]
struct SplFileInfo;

impl PhpObject for SplFileInfo {
    fn class(&self) -> &'static str {
        "SplFileInfo"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The user classes of the test file: `SecurityTestUserWithUnserializableField`
/// (an `\SplFileInfo` in a public property) and
/// `SecurityTestUserWithBrokenSerialize` (one in what `__serialize()`
/// gives).
#[derive(Debug)]
enum TestUser {
    UnserializableField {
        username: String,
        roles: Vec<String>,
    },
    BrokenSerialize,
}

impl TestUser {
    const UNSERIALIZABLE_FIELD: &'static str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SecurityTestUserWithUnserializableField";
    const BROKEN_SERIALIZE: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SecurityTestUserWithBrokenSerialize";
}

impl PhpObject for TestUser {
    fn class(&self) -> &'static str {
        match self {
            Self::UnserializableField { .. } => Self::UNSERIALIZABLE_FIELD,
            Self::BrokenSerialize => Self::BROKEN_SERIALIZE,
        }
    }

    fn properties(&self) -> PhpArray {
        let class = self.class();
        let private = |name: &str| Key::from_bytes(format!("\0{class}\0{name}").as_bytes());
        match self {
            Self::UnserializableField { username, roles } => {
                let mut properties = PhpArray::new();
                properties.insert("file", Value::new_object(SplFileInfo));
                properties.insert(private("username"), Value::from(username.as_str()));
                properties.insert(
                    private("roles"),
                    Value::Array(PhpArray::list(
                        roles.iter().map(|role| Value::from(role.as_str())),
                    )),
                );
                properties
            }
            Self::BrokenSerialize => PhpArray::new(),
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(USER_INTERFACE)
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        match self {
            Self::UnserializableField { .. } => None,
            Self::BrokenSerialize => Some(php_array!["file" => Value::new_object(SplFileInfo)]),
        }
    }
}

impl UserInterface for TestUser {
    fn get_roles(&self) -> Vec<String> {
        match self {
            Self::UnserializableField { roles, .. } => roles.clone(),
            Self::BrokenSerialize => vec!["ROLE_USER".to_owned()],
        }
    }

    fn get_user_identifier(&self) -> String {
        match self {
            Self::UnserializableField { username, .. } => username.clone(),
            Self::BrokenSerialize => "broken-serialize-user".to_owned(),
        }
    }
}

/// `$client->loginUser($user)`: the `LogicException`'s message.
fn login_user_error(client: &SharedClient, user: UserRef) -> String {
    let error = client
        .with_mut(|browser| browser.login_user(user, "main", PhpArray::new()))
        .expect_err("Expected LogicException was not thrown.");
    let Error::Thrown(thrown) = error else {
        panic!("a LogicException, not {error:?}");
    };
    assert_eq!("LogicException", thrown.class);
    thrown.message.to_string_lossy().into_owned()
}

#[test]
fn testLoginUserThrowsContextualErrorWhenUserGraphIsNotSerializable() {
    program::declare(security_controller_program());
    with_test_case(
        CLASS,
        "testLoginUserThrowsContextualErrorWhenUserGraphIsNotSerializable",
        |case| {
            let user = Arc::new(TestUser::UnserializableField {
                username: "the-username".to_owned(),
                roles: vec!["ROLE_FOO".to_owned()],
            });
            let client = create_client(case);
            let message = login_user_error(&client, user);
            assert!(
                message.contains(TestUser::UNSERIALIZABLE_FIELD),
                "{message}"
            );
            assert!(message.contains("not serializable"), "{message}");
            assert!(
                message.contains("Implement \"__serialize()\"/\"__unserialize()\""),
                "{message}"
            );
        },
    );
}

#[test]
fn testLoginUserSuggestsReviewWhenUserAlreadyImplementsSerialize() {
    program::declare(security_controller_program());
    with_test_case(
        CLASS,
        "testLoginUserSuggestsReviewWhenUserAlreadyImplementsSerialize",
        |case| {
            let client = create_client(case);
            let message = login_user_error(&client, Arc::new(TestUser::BrokenSerialize));
            assert!(message.contains(TestUser::BROKEN_SERIALIZE), "{message}");
            assert!(
                message.contains("Review the \"__serialize()\" implementation"),
                "{message}"
            );
        },
    );
}
