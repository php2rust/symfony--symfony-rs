//! Port of `Tests/Logout/LogoutUrlGeneratorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Logout/LogoutUrlGeneratorTest.php

use std::sync::Arc;

use rstest::{fixture, rstest};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::{instance_of, message_of};
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::InMemoryUser;
use symfony_security_http::logout::LogoutUrlGenerator;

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
