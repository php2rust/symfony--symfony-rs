//! Port of `Tests/Logout/LogoutUrlGeneratorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Logout/LogoutUrlGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::http_build_query;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_security_http::http_utils::UrlGenerator;
use php2rs_rustfony_security_http::logout::LogoutUrlGenerator;
use rstest::{fixture, rstest};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::{instance_of, message_of};
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::InMemoryUser;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface, Error as CsrfError};

use crate::common::request;

struct Subject {
    token_storage: Arc<TokenStorage>,
    generator: LogoutUrlGenerator,
}

#[fixture]
fn subject() -> Subject {
    let request_stack = RequestStack::default();
    request_stack.push(request());

    let token_storage = Arc::new(TokenStorage::new());
    let generator = LogoutUrlGenerator::new(Some(request_stack), None, Some(token_storage.clone()));
    Subject {
        token_storage,
        generator,
    }
}

impl Subject {
    fn register(&self, context: Option<&str>) {
        self.generator
            .register_listener("secured_area", "/logout", None, None, None, context);
    }

    fn logout_path(&self, key: Option<&str>) -> String {
        self.generator
            .get_logout_path(key)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    fn set_token(&self, name: &str, firewall: &str) {
        let user = InMemoryUser::new(Some(name), Some("password"), Vec::new(), true)
            .unwrap()
            .into_ref();
        let token = UsernamePasswordToken::new(user, firewall, Vec::new())
            .unwrap()
            .into_ref();
        self.token_storage.set_token(Some(token)).unwrap();
    }

    fn assert_invalid_argument(&self, key: Option<&str>, message: &str) {
        let e = self.generator.get_logout_path(key).unwrap_err();
        assert!(instance_of(&*e, "InvalidArgumentException"));
        assert_eq!(message, message_of(&*e).to_string_lossy());
    }
}

#[rstest]
fn testGetLogoutPath(subject: Subject) {
    subject.register(None);

    assert_eq!("/logout", subject.logout_path(Some("secured_area")));
}

#[rstest]
fn testGetLogoutPathWithoutLogoutListenerRegisteredForKeyThrowsException(subject: Subject) {
    subject.register(None);

    subject.assert_invalid_argument(
        Some("unregistered_key"),
        "No LogoutListener found for firewall key \"unregistered_key\".",
    );
}

#[rstest]
fn testGuessFromToken(subject: Subject) {
    subject.set_token("user", "secured_area");
    subject.register(None);

    assert_eq!("/logout", subject.logout_path(None));
}

#[rstest]
fn testGuessFromCurrentFirewallKey(subject: Subject) {
    subject.register(None);
    subject
        .generator
        .set_current_firewall(Some("secured_area"), None);

    assert_eq!("/logout", subject.logout_path(None));
}

#[rstest]
fn testGuessFromCurrentFirewallContext(subject: Subject) {
    subject.register(Some("secured"));
    subject
        .generator
        .set_current_firewall(Some("admin"), Some("secured"));

    assert_eq!("/logout", subject.logout_path(None));
}

#[rstest]
fn testGuessFromTokenWithoutFirewallNameFallbacksToCurrentFirewall(subject: Subject) {
    subject.set_token("username", "provider");
    subject.register(None);
    subject
        .generator
        .set_current_firewall(Some("secured_area"), None);

    assert_eq!("/logout", subject.logout_path(None));
}

#[rstest]
fn testUnableToGuessWithoutCurrentFirewallThrowsException(subject: Subject) {
    subject.register(None);

    subject.assert_invalid_argument(
        None,
        "This request is not behind a firewall, pass the firewall name manually to generate a logout URL.",
    );
}

#[rstest]
fn testUnableToGuessWithCurrentFirewallThrowsException(subject: Subject) {
    subject.register(None);
    subject.generator.set_current_firewall(Some("admin"), None);

    subject.assert_invalid_argument(
        None,
        "Unable to find logout in the current firewall, pass the firewall name manually to generate a logout URL.",
    );
}

#[rstest]
fn testStateLeakWhenCalledTwiceWithoutReset(subject: Subject) {
    subject.register(None);

    subject
        .generator
        .set_current_firewall(Some("secured_area"), None);
    assert_eq!("/logout", subject.logout_path(None));

    subject.generator.reset();

    subject.assert_invalid_argument(
        None,
        "This request is not behind a firewall, pass the firewall name manually to generate a logout URL.",
    );
}

/// `$this->createMock(CsrfTokenManagerInterface::class)`: `getToken()`
/// gives the token `T0K3N`.
#[derive(Debug)]
struct TokenManager {
    /// The identifier that `getToken()` must get.
    token_id: &'static str,
}

impl CsrfTokenManagerInterface for TokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        assert_eq!(self.token_id, token_id);
        Ok(CsrfToken::new(token_id, Some("T0K3N")))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        self.get_token(token_id)
    }

    fn remove_token(&self, _token_id: &str) -> Result<Option<String>, CsrfError> {
        Ok(None)
    }

    fn is_token_valid(&self, _token: &CsrfToken) -> Result<bool, CsrfError> {
        Ok(false)
    }
}

/// `$this->createStub(UrlGeneratorInterface::class)` with this
/// `generate()`.
struct StubRouter(fn(&PhpArray) -> Vec<u8>);

impl UrlGenerator for StubRouter {
    fn generate(
        &self,
        _name: &[u8],
        parameters: PhpArray,
        _reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        Ok(PhpString::from((self.0)(&parameters)))
    }

    fn context_base_url(&self) -> PhpString {
        PhpString::from("")
    }

    fn set_context_base_url(&self, _base_url: &[u8]) {}
}

/// The logout form of `secured_area`.
fn assert_logout_form(generator: &LogoutUrlGenerator, expected: PhpArray) {
    let form = generator.get_logout_form(Some("secured_area")).unwrap();

    assert!(
        Value::Array(form.to_array()).identical(&Value::Array(expected)),
        "{form:?}"
    );
}

#[rstest]
fn testGetLogoutFormWithoutCsrfProtection(subject: Subject) {
    subject.register(None);

    assert_logout_form(
        &subject.generator,
        php_array!["action" => "/logout", "fields" => PhpArray::new(), "csrf_field" => Value::Null],
    );
}

#[rstest]
fn testGetLogoutFormCarriesTheCsrfTokenUnderTheConfiguredParameter(subject: Subject) {
    subject.generator.register_listener(
        "secured_area",
        "/logout",
        Some("logout_id"),
        Some("_token"),
        Some(Arc::new(TokenManager {
            token_id: "logout_id",
        })),
        None,
    );

    assert_logout_form(
        &subject.generator,
        php_array![
            "action" => "/logout",
            "fields" => php_array!["_token" => "T0K3N"],
            "csrf_field" => "_token",
        ],
    );
}

/// A generator whose `secured_area` logs out at the route `app_logout`.
fn route_generator(subject: Subject, generate: fn(&PhpArray) -> Vec<u8>) -> LogoutUrlGenerator {
    let request_stack = RequestStack::default();
    request_stack.push(request());
    let generator = LogoutUrlGenerator::new(
        Some(request_stack),
        Some(Arc::new(StubRouter(generate))),
        Some(subject.token_storage),
    );
    register_csrf(&generator, "app_logout");
    generator
}

fn register_csrf(generator: &LogoutUrlGenerator, logout_path: &str) {
    generator.register_listener(
        "secured_area",
        logout_path,
        Some("logout"),
        Some("_csrf_token"),
        Some(Arc::new(TokenManager { token_id: "logout" })),
        None,
    );
}

#[rstest]
fn testGetLogoutFormFromARouteName(subject: Subject) {
    let generator = route_generator(subject, |parameters| {
        let mut url = b"/logout".to_vec();
        if !parameters.is_empty() {
            url.push(b'?');
            url.extend(http_build_query(parameters, b"&").unwrap());
        }
        url
    });

    assert_logout_form(
        &generator,
        php_array![
            "action" => "/logout",
            "fields" => php_array!["_csrf_token" => "T0K3N"],
            "csrf_field" => "_csrf_token",
        ],
    );
}

#[rstest]
fn testGetLogoutFormNamesNoCsrfFieldWhenTheRouteTakesTheTokenAsAPlaceholder(subject: Subject) {
    let generator = route_generator(subject, |parameters| {
        let mut url = b"/logout/".to_vec();
        url.extend(
            parameters
                .get(&php2rs_compatibility_tools::value::Key::from("_csrf_token"))
                .and_then(Value::to_php_string)
                .unwrap()
                .as_bytes(),
        );
        url
    });

    assert_logout_form(
        &generator,
        php_array![
            "action" => "/logout/T0K3N",
            "fields" => PhpArray::new(),
            "csrf_field" => Value::Null,
        ],
    );
}

#[rstest]
fn testTheLogoutFormAndTheLogoutPathCarryTheSameParameters(subject: Subject) {
    register_csrf(&subject.generator, "/logout");

    let form = subject
        .generator
        .get_logout_form(Some("secured_area"))
        .unwrap();

    let fields = http_build_query(&form.fields, b"&").unwrap();
    assert_eq!(
        subject.logout_path(Some("secured_area")),
        format!(
            "{}?{}",
            form.action.to_string_lossy(),
            String::from_utf8(fields).unwrap()
        )
    );
}
