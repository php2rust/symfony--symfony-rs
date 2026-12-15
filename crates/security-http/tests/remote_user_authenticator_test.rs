//! Port of `Tests/Authenticator/RemoteUserAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/RemoteUserAuthenticatorTest.php

use std::sync::Arc;

use php_value::{Handle, PhpArray, php_array};
use rstest::rstest;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::PreAuthenticatedToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::{EquatableInterface, UserRef};
use symfony_security_http::authentication::AuthenticatorInterface;
use symfony_security_http::authenticator::RemoteUserAuthenticator;

/// `new Request([], [], [], [], [], $server)`.
fn create_request(server: PhpArray) -> RequestHandle {
    let parameters = Parameters {
        server,
        ..Default::default()
    };
    Handle::new(Request::new(parameters).unwrap())
}

fn user(identifier: &str) -> UserRef {
    Arc::new(InMemoryUser::new(Some(identifier), None, Vec::new(), true).unwrap())
}

/// `provideAuthenticators()`.
fn authenticator(
    parameter_name: Option<&str>,
) -> (Arc<InMemoryUserProvider>, RemoteUserAuthenticator) {
    let user_provider = Arc::new(InMemoryUserProvider::default());
    let authenticator = RemoteUserAuthenticator::new(
        user_provider.clone(),
        Arc::new(TokenStorage::new()),
        "main",
        parameter_name,
        None,
    );
    (user_provider, authenticator)
}

#[rstest]
#[case::default(None, "REMOTE_USER")]
#[case::custom(Some("CUSTOM_USER_PARAMETER"), "CUSTOM_USER_PARAMETER")]
fn testSupport(#[case] key: Option<&str>, #[case] parameter_name: &str) {
    let (_, authenticator) = authenticator(key);
    let request = create_request(php_array![parameter_name => "TheUsername"]);

    assert_eq!(Some(true), authenticator.supports(&request).unwrap());
}

#[test]
fn testSupportNoUser() {
    let authenticator = RemoteUserAuthenticator::new(
        Arc::new(InMemoryUserProvider::default()),
        Arc::new(TokenStorage::new()),
        "main",
        None,
        None,
    );

    assert_eq!(
        Some(false),
        authenticator
            .supports(&create_request(PhpArray::new()))
            .unwrap()
    );
    assert_eq!(
        Some(false),
        authenticator
            .supports(&create_request(php_array!["REMOTE_USER" => ""]))
            .unwrap()
    );
}

#[test]
fn testSupportTokenStorageWithToken() {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage
        .set_token(Some(
            PreAuthenticatedToken::new(user("username"), "main", Vec::new())
                .unwrap()
                .into_ref(),
        ))
        .unwrap();

    let authenticator = RemoteUserAuthenticator::new(
        Arc::new(InMemoryUserProvider::default()),
        token_storage,
        "main",
        None,
        None,
    );

    assert_eq!(
        Some(false),
        authenticator
            .supports(&create_request(php_array!["REMOTE_USER" => "username"]))
            .unwrap()
    );
    assert_eq!(
        Some(true),
        authenticator
            .supports(&create_request(
                php_array!["REMOTE_USER" => "another_username"]
            ))
            .unwrap()
    );
}

#[rstest]
#[case::default(None, "REMOTE_USER")]
#[case::custom(Some("CUSTOM_USER_PARAMETER"), "CUSTOM_USER_PARAMETER")]
fn testAuthenticate(#[case] key: Option<&str>, #[case] parameter_name: &str) {
    let (user_provider, authenticator) = authenticator(key);
    let request = create_request(php_array![parameter_name => "TheUsername"]);

    authenticator.supports(&request).unwrap();

    let user = user("TheUsername");
    user_provider.create_user(&user).unwrap();

    let mut passport = authenticator.authenticate(&request).unwrap();
    let user = (&*user as &dyn php_value::PhpObject)
        .downcast_ref::<InMemoryUser>()
        .unwrap();
    assert!(user.is_equal_to(&*passport.get_user().unwrap()));
}
