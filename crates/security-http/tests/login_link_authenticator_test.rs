//! Port of Symfony\Component\Security\Http\Tests\Authenticator\LoginLinkAuthenticatorTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/Authenticator/LoginLinkAuthenticatorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString};
use php2rs_rustfony_security_http::authentication::authenticator_manager::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::LoginLinkAuthenticator;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    UserBadge, remember_me_badge, user_badge,
};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use php2rs_rustfony_security_http::login_link::exception::{
    INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION, expired_login_link,
};
use php2rs_rustfony_security_http::login_link::{LoginLinkDetails, LoginLinkHandlerInterface};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::instance_of;
use symfony_security_core::Error;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{StubFailureHandler, StubSuccessHandler, collect_unsupported_reasons};

/// `$this->createMock(LoginLinkHandlerInterface::class)`: records the
/// requests of `consumeLoginLink()` and gives back `result`.
struct MockLoginLinkHandler {
    result: Option<Result<UserRef, Error>>,
    consumed: Mutex<Vec<RequestHandle>>,
}

impl MockLoginLinkHandler {
    fn returning(result: Option<Result<UserRef, Error>>) -> Arc<Self> {
        Arc::new(Self {
            result,
            consumed: Mutex::new(Vec::new()),
        })
    }

    fn consumed(&self) -> Vec<RequestHandle> {
        self.consumed.lock().unwrap().clone()
    }
}

impl LoginLinkHandlerInterface for MockLoginLinkHandler {
    fn create_login_link(
        &self,
        _user: &UserRef,
        _request: Option<&RequestHandle>,
        _lifetime: Option<i64>,
        _parameters: &PhpArray,
    ) -> Result<LoginLinkDetails, Error> {
        unreachable!("createLoginLink() is not expected")
    }

    fn consume_login_link(&self, request: &RequestHandle) -> Result<UserRef, Error> {
        self.consumed.lock().unwrap().push(request.clone());
        self.result
            .clone()
            .unwrap_or_else(|| unreachable!("consumeLoginLink() is not configured"))
    }
}

/// `new LoginLinkAuthenticator($loginLinkHandler, new HttpUtils(),
/// $successHandler, $failureHandler, $options)`.
fn authenticator(
    login_link_handler: Arc<MockLoginLinkHandler>,
    check_route: Option<&str>,
    check_post_only: bool,
) -> LoginLinkAuthenticator {
    LoginLinkAuthenticator::new(
        login_link_handler,
        Arc::new(HttpUtils::new(None, None, None, None)),
        Arc::new(StubSuccessHandler),
        Arc::new(StubFailureHandler),
        check_route,
        check_post_only,
    )
}

/// `Request::create($uri, $method)`.
fn create(uri: &str, method: &str) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// `provideSupportData()`.
#[rstest]
#[case::check_route("/validate_link?hash=abc123", "GET", false, true)]
#[case::other_path("/login?hash=abc123", "GET", false, false)]
#[case::check_post_only_get("/validate_link?hash=abc123", "GET", true, false)]
#[case::check_post_only_post("/validate_link?hash=abc123", "POST", true, true)]
fn testSupport(
    #[case] uri: &str,
    #[case] method: &str,
    #[case] check_post_only: bool,
    #[case] supported: bool,
) {
    let authenticator = authenticator(
        MockLoginLinkHandler::returning(None),
        Some("/validate_link"),
        check_post_only,
    );

    assert_eq!(
        authenticator.supports(&create(uri, method)).unwrap(),
        Some(supported)
    );
}

#[test]
fn testSuccessfulAuthenticate() {
    let request = create("/login/link/check?stuff=1&user=weaverryan", "GET");
    let user = InMemoryUser::new(Some("John"), Some("password"), Vec::new(), true)
        .unwrap()
        .into_ref();
    let login_link_handler = MockLoginLinkHandler::returning(Some(Ok(user.clone())));

    let passport = authenticator(login_link_handler.clone(), None, false)
        .authenticate(&request)
        .unwrap();

    assert!(passport.is_self_validating());
    let user_badge = passport.badge::<UserBadge>(user_badge::CLASS).unwrap();
    assert!(Arc::ptr_eq(&user_badge.get_user().unwrap(), &user));
    assert_eq!(user_badge.get_user_identifier().unwrap(), "weaverryan");
    let consumed = login_link_handler.consumed();
    assert_eq!(consumed.len(), 1);
    assert!(consumed[0].same(&request));
}

#[test]
fn testUnsuccessfulAuthenticate() {
    let request = create("/login/link/check?stuff=1&user=weaverryan", "GET");
    let login_link_handler =
        MockLoginLinkHandler::returning(Some(Err(expired_login_link("", None))));

    let passport = authenticator(login_link_handler.clone(), None, false)
        .authenticate(&request)
        .unwrap();

    // trigger the user loader to try to load the user
    let Err(e) = passport
        .badge::<UserBadge>(user_badge::CLASS)
        .unwrap()
        .get_user()
    else {
        panic!("InvalidLoginLinkAuthenticationException expected");
    };
    assert!(e.is_a(INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION), "{e:?}");
    assert_eq!(login_link_handler.consumed().len(), 1);
}

#[test]
fn testMissingUser() {
    let request = create("/login/link/check?stuff=1", "GET");
    let login_link_handler = MockLoginLinkHandler::returning(None);

    let Err(e) = authenticator(login_link_handler.clone(), None, false).authenticate(&request)
    else {
        panic!("InvalidLoginLinkAuthenticationException expected");
    };

    let e = e.downcast_ref::<Error>().expect("a security-core error");
    assert!(e.is_a(INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION), "{e:?}");
    assert_eq!(login_link_handler.consumed().len(), 0);
}

#[test]
fn testPassportBadges() {
    let request = create("/login/link/check?stuff=1&user=weaverryan", "GET");

    let passport = authenticator(MockLoginLinkHandler::returning(None), None, false)
        .authenticate(&request)
        .unwrap();

    assert!(passport.has_badge(remember_me_badge::CLASS));
}

#[test]
fn testArrayUser() {
    let request = create("/login/link/check?user[]=alice", "GET");
    let login_link_handler = MockLoginLinkHandler::returning(None);

    let Err(e) = authenticator(login_link_handler.clone(), None, false).authenticate(&request)
    else {
        panic!("BadRequestException expected");
    };

    assert!(
        instance_of(
            &*e,
            "Symfony\\Component\\HttpFoundation\\Exception\\BadRequestException"
        ),
        "{e}"
    );
    assert_eq!(login_link_handler.consumed().len(), 0);
}

#[test]
fn testUserWithZeroIdentifier() {
    let request = create("/login/link/check?user=0", "GET");
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("0"), Some("password"), Vec::new(), true).unwrap());
    let login_link_handler = MockLoginLinkHandler::returning(Some(Ok(user.clone())));

    let mut passport = authenticator(login_link_handler.clone(), None, false)
        .authenticate(&request)
        .unwrap();

    assert_eq!(
        "0",
        passport
            .badge::<UserBadge>(user_badge::CLASS)
            .unwrap()
            .get_user_identifier()
            .unwrap()
    );
    assert!(Arc::ptr_eq(&user, &passport.get_user().unwrap()));
    assert_eq!(login_link_handler.consumed().len(), 1);
}

/// `provideUnsupportedReasons()`.
#[rstest]
#[case::other_path(
    false,
    create("/login?hash=abc123", "GET"),
    &["the request path \"/login\" does not match the \"check_route\" option \"/validate_link\""]
)]
#[case::not_a_post(
    true,
    create("/validate_link?hash=abc123", "GET"),
    &["the request method is \"GET\", and the \"check_post_only\" option requires POST"]
)]
#[case::supported(false, create("/validate_link?hash=abc123", "GET"), &[])]
fn testUnsupportedReasons(
    #[case] check_post_only: bool,
    #[case] request: RequestHandle,
    #[case] expected_reasons: &[&str],
) {
    let reasons = collect_unsupported_reasons(&request);
    let authenticator = authenticator(
        MockLoginLinkHandler::returning(None),
        Some("/validate_link"),
        check_post_only,
    );

    assert_eq!(
        Some(expected_reasons.is_empty()),
        authenticator.supports(&request).unwrap()
    );
    assert_eq!(expected_reasons, reasons.all());
}
