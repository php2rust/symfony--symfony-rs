//! Port of `Tests/Authenticator/HttpBasicAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/HttpBasicAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, php_array};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::HttpBasicAuthenticator;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    PasswordUpgradeBadge, password_upgrade_badge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::{
    PasswordCredentials, password_credentials,
};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::{EquatableInterface, UserRef};

use crate::common::{authentication_methods, collect_unsupported_reasons};
use crate::fixtures::PasswordUpgraderProvider;
use crate::form_login_authenticator_test::in_memory_provider;

/// `new InMemoryUserProvider()`.
#[fixture]
fn user_provider() -> Arc<InMemoryUserProvider> {
    Arc::new(InMemoryUserProvider::default())
}

/// `new Request([], [], [], [], [], $server)`.
fn request(server: PhpArray) -> RequestHandle {
    let parameters = Parameters {
        server,
        ..Default::default()
    };
    Handle::new(Request::new(parameters).unwrap())
}

fn credentials_request() -> RequestHandle {
    request(php_array!["PHP_AUTH_USER" => "TheUsername", "PHP_AUTH_PW" => "ThePassword"])
}

#[rstest]
fn testExtractCredentialsAndUserFromRequest(user_provider: Arc<InMemoryUserProvider>) {
    let authenticator = HttpBasicAuthenticator::new("test", user_provider.clone(), None);
    let user =
        InMemoryUser::new(Some("TheUsername"), Some("ThePassword"), Vec::new(), true).unwrap();
    let user: UserRef = Arc::new(user);
    user_provider.create_user(&user).unwrap();

    let mut passport = authenticator.authenticate(&credentials_request()).unwrap();
    let credentials = passport
        .badge::<PasswordCredentials>(password_credentials::CLASS)
        .unwrap();
    assert_eq!("ThePassword", credentials.get_password().unwrap());
    assert_eq!(vec!["pwd"], authentication_methods(&passport));

    let loaded = passport.get_user().unwrap();
    let user = (&*user as &dyn php2rs_compatibility_tools::value::PhpObject)
        .downcast_ref::<InMemoryUser>()
        .unwrap();
    assert!(user.is_equal_to(&*loaded));
}

#[rstest]
#[case::nothing(PhpArray::new())]
#[case::password_only(php_array!["PHP_AUTH_PW" => "ThePassword"])]
fn testHttpBasicServerParametersMissing(
    user_provider: Arc<InMemoryUserProvider>,
    #[case] server: PhpArray,
) {
    let authenticator = HttpBasicAuthenticator::new("test", user_provider, None);

    assert_eq!(
        Some(false),
        authenticator.supports(&request(server)).unwrap()
    );
}

#[test]
fn testUpgradePassword() {
    let authenticator = HttpBasicAuthenticator::new(
        "test",
        Arc::new(PasswordUpgraderProvider(in_memory_provider())),
        None,
    );

    let passport = authenticator.authenticate(&credentials_request()).unwrap();

    assert!(passport.has_badge(password_upgrade_badge::CLASS));
    let badge = passport
        .badge::<PasswordUpgradeBadge>(password_upgrade_badge::CLASS)
        .unwrap();
    assert_eq!(
        "ThePassword",
        badge.get_and_erase_plaintext_password().unwrap()
    );
}

#[rstest]
fn testUnsupportedReasons(user_provider: Arc<InMemoryUserProvider>) {
    let authenticator = HttpBasicAuthenticator::new("test", user_provider, None);

    let missing = request(PhpArray::new());
    let reasons = collect_unsupported_reasons(&missing);

    assert_eq!(Some(false), authenticator.supports(&missing).unwrap());
    assert_eq!(
        vec!["the request has no HTTP basic credentials, as \"PHP_AUTH_USER\" is not set"],
        reasons.all()
    );

    let request = credentials_request();
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(Some(true), authenticator.supports(&request).unwrap());
    assert_eq!(0, reasons.all().len());
}
