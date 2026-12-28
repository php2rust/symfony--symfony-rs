//! Port of `Tests/Authenticator/RemoteUserAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/RemoteUserAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::RemoteUserAuthenticator;
use rstest::rstest;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::PreAuthenticatedToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::{EquatableInterface, UserRef};

use crate::common::{collect_unsupported_reasons, mock_session};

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
    let user = (&*user as &dyn php2rs_compatibility_tools::value::PhpObject)
        .downcast_ref::<InMemoryUser>()
        .unwrap();
    assert!(user.is_equal_to(&*passport.get_user().unwrap()));
}

/// `new RemoteUserAuthenticator(new InMemoryUserProvider(), $tokenStorage,
/// 'main')`.
fn with_token_storage(token_storage: &Arc<TokenStorage>) -> RemoteUserAuthenticator {
    RemoteUserAuthenticator::new(
        Arc::new(InMemoryUserProvider::default()),
        token_storage.clone(),
        "main",
        None,
        None,
    )
}

/// `new PreAuthenticatedToken(new InMemoryUser('username', null), 'main')`
/// in the storage.
fn set_token(token_storage: &TokenStorage) {
    let token = PreAuthenticatedToken::new(user("username"), "main", Vec::new()).unwrap();
    token_storage.set_token(Some(Arc::new(token))).unwrap();
}

/// `createRequest([])` with a mock session and its cookie.
fn request_with_previous_session() -> RequestHandle {
    let request = create_request(PhpArray::new());
    request.with_mut(|r| {
        let session = mock_session();
        let name = session.get_name();
        r.set_session(session);
        r.cookies_mut()
            .set(&name, Value::from("session-id"))
            .unwrap();
    });
    request
}

#[test]
fn testSupportNoUserClearsToken() {
    let token_storage = Arc::new(TokenStorage::new());
    let authenticator = with_token_storage(&token_storage);

    for server in [PhpArray::new(), php_array!["REMOTE_USER" => ""]] {
        set_token(&token_storage);
        assert_eq!(
            Some(false),
            authenticator.supports(&create_request(server)).unwrap()
        );
        assert!(token_storage.get_token().unwrap().is_none());
    }
}

#[test]
fn testSupportUserNamedZero() {
    let (_, authenticator) = authenticator(None);

    assert_eq!(
        Some(true),
        authenticator
            .supports(&create_request(php_array!["REMOTE_USER" => "0"]))
            .unwrap()
    );
}

#[test]
fn testSupportNoUserClearsTokenLoadedLaterFromSession() {
    let token_storage = Arc::new(TokenStorage::new());
    let authenticator = with_token_storage(&token_storage);

    let request = request_with_previous_session();

    assert_eq!(None, authenticator.supports(&request).unwrap());

    set_token(&token_storage);
    assert_eq!(Some(false), authenticator.supports(&request).unwrap());
    assert!(token_storage.get_token().unwrap().is_none());
}

#[test]
fn testSupportNoUserWhenAnotherPreAuthenticatedUserIsFound() {
    let (_, authenticator) = authenticator(None);

    let request = request_with_previous_session();
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_pre_authenticated_username", Value::from("username"));
    });

    assert_eq!(Some(false), authenticator.supports(&request).unwrap());
}

#[test]
fn testUnsupportedReasons() {
    let token_storage = Arc::new(TokenStorage::new());
    let authenticator = with_token_storage(&token_storage);

    for (server, expected_reasons) in [
        (
            PhpArray::new(),
            vec!["User key was not found: \"REMOTE_USER\"."],
        ),
        (
            php_array!["REMOTE_USER" => ""],
            vec!["User key is empty: \"REMOTE_USER\"."],
        ),
        (
            php_array!["REMOTE_USER" => "username"],
            vec!["the user \"username\" already has a pre-authenticated token for this firewall"],
        ),
        (php_array!["REMOTE_USER" => "another_username"], vec![]),
    ] {
        if server.get(&"REMOTE_USER".into()) == Some(&Value::from("username")) {
            set_token(&token_storage);
        }
        let request = create_request(server);
        let reasons = collect_unsupported_reasons(&request);

        assert_eq!(
            Some(expected_reasons.is_empty()),
            authenticator.supports(&request).unwrap()
        );
        assert_eq!(expected_reasons, reasons.all());
    }
}
