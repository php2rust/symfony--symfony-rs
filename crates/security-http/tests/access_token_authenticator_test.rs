//! Port of `Tests/Authenticator/AccessTokenAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AccessTokenAuthenticatorTest.php

use std::sync::{Arc, Mutex};

use php_value::{Handle, php_array};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_http::access_token::{
    AccessTokenExtractorInterface, AccessTokenHandlerInterface, HeaderAccessTokenExtractor,
};
use symfony_security_http::authentication::AuthenticatorInterface;
use symfony_security_http::authenticator::passport::badge::UserBadge;
use symfony_security_http::authenticator::{AccessTokenAuthenticator, FallbackUserLoader};

use crate::common::security_error;
use crate::form_login_authenticator_test::in_memory_provider;

/// `new InMemoryUserProvider(['test' => ['password' => 's$cr$t']])`.
#[fixture]
fn user_provider() -> Arc<dyn UserProviderInterface> {
    Arc::new(in_memory_provider())
}

/// `$this->createMock(AccessTokenExtractorInterface::class)`: the token
/// it gives, and the URIs of the requests it was called with.
struct MockExtractor {
    token: Option<&'static str>,
    calls: Mutex<Vec<String>>,
}

impl MockExtractor {
    fn returning(token: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self {
            token,
            calls: Mutex::default(),
        })
    }
}

impl AccessTokenExtractorInterface for MockExtractor {
    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable> {
        self.calls
            .lock()
            .unwrap()
            .push(request.get_uri().unwrap().to_string_lossy().into_owned());
        Ok(self.token.map(str::to_owned))
    }
}

/// The badge `getUserBadgeFrom()` gives.
#[derive(Clone, Copy)]
enum Badge {
    /// `new UserBadge('john', static fn () => new InMemoryUser('john',
    /// null))`.
    John,
    /// `new UserBadge('test')`.
    WithoutLoader,
    /// `new UserBadge('test', new FallbackUserLoader(static fn () => new
    /// InMemoryUser('john', null)))`.
    Fallback,
}

fn john() -> UserRef {
    Arc::new(InMemoryUser::new(Some("john"), None, Vec::new(), true).unwrap())
}

/// `$this->createMock(AccessTokenHandlerInterface::class)`.
struct MockHandler {
    badge: Badge,
    calls: Mutex<Vec<String>>,
}

impl AccessTokenHandlerInterface for MockHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        self.calls.lock().unwrap().push(access_token.to_owned());
        match self.badge {
            Badge::John => UserBadge::with_loader("john", |_, _| Ok(Some(john()))),
            Badge::WithoutLoader => UserBadge::new("test", None, None, None),
            Badge::Fallback => UserBadge::with_fallback_loader(
                "test",
                FallbackUserLoader::new(|_, _| Ok(Some(john()))),
            ),
        }
    }
}

/// `Request::create('/test')`.
fn request() -> RequestHandle {
    Handle::new(Request::create("/test").unwrap())
}

#[test]
fn testAuthenticateWithoutAccessToken() {
    let request = request();

    let access_token_extractor = MockExtractor::returning(None);

    let authenticator = AccessTokenAuthenticator::new(
        Arc::new(MockHandler {
            badge: Badge::John,
            calls: Mutex::default(),
        }),
        access_token_extractor.clone(),
        None,
        None,
        None,
        None,
    );

    let Err(e) = authenticator.authenticate(&request) else {
        panic!("a BadCredentialsException");
    };
    let e = security_error(&e);
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!("Invalid credentials.", e.message);
    assert_eq!(
        vec!["http://localhost/test".to_owned()],
        *access_token_extractor.calls.lock().unwrap()
    );
}

/// The user identifier of the passport for the badge `getUserBadgeFrom()`
/// gives.
fn authenticate(user_provider: Arc<dyn UserProviderInterface>, badge: Badge) -> String {
    let request = request();

    let access_token_handler = Arc::new(MockHandler {
        badge,
        calls: Mutex::default(),
    });
    let access_token_extractor = MockExtractor::returning(Some("test"));

    let authenticator = AccessTokenAuthenticator::new(
        access_token_handler.clone(),
        access_token_extractor.clone(),
        Some(user_provider),
        None,
        None,
        None,
    );

    let mut passport = authenticator.authenticate(&request).unwrap();

    assert_eq!(1, access_token_extractor.calls.lock().unwrap().len());
    assert_eq!(
        vec!["test".to_owned()],
        *access_token_handler.calls.lock().unwrap()
    );
    passport.get_user().unwrap().get_user_identifier()
}

#[rstest]
fn testAuthenticateWithoutProvider(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("john", authenticate(user_provider, Badge::John));
}

#[rstest]
fn testAuthenticateWithoutUserLoader(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("test", authenticate(user_provider, Badge::WithoutLoader));
}

#[rstest]
fn testAuthenticateWithUserLoader(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("john", authenticate(user_provider, Badge::John));
}

#[rstest]
fn testAuthenticateWithFallbackUserLoader(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("test", authenticate(user_provider, Badge::Fallback));
}

#[rstest]
#[case::token("Bearer token", Some("token"))]
#[case::dots("Bearer mF_9.B5f-4.1JqM", Some("mF_9.B5f-4.1JqM"))]
#[case::padding(
    "Bearer d3JvbmdfcmVnZXhwX2V4bWFwbGU=",
    Some("d3JvbmdfcmVnZXhwX2V4bWFwbGU=")
)]
#[case::space("Bearer Not Valid", None)]
#[case::parentheses("Bearer (NotOK123)", None)]
fn testAccessTokenHeaderRegex(#[case] input: &str, #[case] expected_token: Option<&str>) {
    // Given
    let extractor = HeaderAccessTokenExtractor::default();
    let mut request = Request::create_with(
        "/test",
        Create {
            method: Some("GET".into()),
            server: php_array!["HTTP_AUTHORIZATION" => input],
            ..Default::default()
        },
    )
    .unwrap();

    // When
    let token = extractor.extract_access_token(&mut request).unwrap();

    // Then
    assert_eq!(expected_token, token.as_deref());
}
