//! Port of `Tests/Authenticator/RememberMeAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/RememberMeAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::RememberMeAuthenticator;
use php2rs_rustfony_security_http::remember_me::RememberMeDetails;
use php2rs_rustfony_security_http::remember_me::response_listener::COOKIE_ATTR_NAME;
use rstest::{fixture, rstest};
use symfony_http_foundation::cookie::{Cookie, Options};
use symfony_http_foundation::cookie_object::CookieObject;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::InMemoryUser;

use crate::common::{MockRememberMeHandler, collect_unsupported_reasons, security_error};

/// `setUp()`.
struct Setup {
    token_storage: Arc<TokenStorage>,
    authenticator: RememberMeAuthenticator,
}

#[fixture]
fn setup() -> Setup {
    let token_storage = Arc::new(TokenStorage::new());
    let authenticator = RememberMeAuthenticator::new(
        Arc::new(MockRememberMeHandler::default()),
        token_storage.clone(),
        "_remember_me_cookie",
        None,
    );
    Setup {
        token_storage,
        authenticator,
    }
}

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// `Request::create('/', 'GET', [], ['_remember_me_cookie' => $value])`.
fn with_cookie(value: &str) -> RequestHandle {
    with_cookie_value(Value::from(value))
}

fn with_cookie_value(value: Value) -> RequestHandle {
    Handle::new(
        Request::create_with(
            "/",
            Create {
                method: Some("GET".into()),
                cookies: PhpArray::from_iter([("_remember_me_cookie", value)]),
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

#[rstest]
fn testSupportsTokenStorageWithToken(setup: Setup) {
    let user = Arc::new(
        InMemoryUser::new(Some("username"), Some("credentials"), Vec::new(), true).unwrap(),
    );
    let roles = vec![];
    setup
        .token_storage
        .set_token(Some(Arc::new(
            UsernamePasswordToken::new(user, "main", roles).unwrap(),
        )))
        .unwrap();

    assert_eq!(
        Some(false),
        setup.authenticator.supports(&create("/")).unwrap()
    );
}

/// `provideSupportsData()`.
#[rstest]
#[case::no_cookie(create("/"), Some(false))]
#[case::cookie(with_cookie("rememberme"), None)]
#[case::cleared_cookie(
    {
        let request = with_cookie("rememberme");
        let cookie = Cookie::new("_remember_me_cookie", Options::default()).unwrap();
        request.with_mut(|r| r.attributes_mut().set(COOKIE_ATTR_NAME, CookieObject::value(cookie)));
        request
    },
    Some(false)
)]
#[case::zero(with_cookie("0"), Some(false))]
fn testSupports(setup: Setup, #[case] request: RequestHandle, #[case] support: Option<bool>) {
    assert_eq!(support, setup.authenticator.supports(&request).unwrap());
}

/// `authenticate()` with the cookie value, then `getUser()`: the handler
/// consumes the details.
fn authenticate_consumes(setup: &Setup, cookie: &str, remember_me_details: &RememberMeDetails) {
    let remember_me_handler = Arc::new(MockRememberMeHandler::default());
    let request = with_cookie(cookie);
    let mut passport = RememberMeAuthenticator::new(
        remember_me_handler.clone(),
        setup.token_storage.clone(),
        "_remember_me_cookie",
        None,
    )
    .authenticate(&request)
    .unwrap();

    passport.get_user().unwrap(); // trigger the user loader
    assert_eq!(
        vec![remember_me_details.clone()],
        *remember_me_handler.consumed.lock().unwrap()
    );
}

#[rstest]
fn testAuthenticate(setup: Setup) {
    let remember_me_details = RememberMeDetails::new("wouter", 1, "secret");
    authenticate_consumes(
        &setup,
        &remember_me_details.to_string(),
        &remember_me_details,
    );
}

#[rstest]
fn testAuthenticateLegacyCookieFormat(setup: Setup) {
    let remember_me_details = RememberMeDetails::new("wouter", 1, "secret");
    let class = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser".replace('\\', ".");
    authenticate_consumes(
        &setup,
        &format!("{class}{remember_me_details}"),
        &remember_me_details,
    );
}

#[rstest]
fn testAuthenticateWithoutToken(setup: Setup) {
    let Err(e) = setup.authenticator.authenticate(&create("/")) else {
        panic!("a LogicException");
    };

    assert!(security_error(&e).is_a("\\LogicException"));
}

#[rstest]
fn testAuthenticateWithoutOldToken(setup: Setup) {
    let request = with_cookie(&php2rs_compatibility_tools::value::base64::encode(
        b"foo:bar",
    ));

    let Err(e) = setup.authenticator.authenticate(&request) else {
        panic!("an AuthenticationException");
    };

    assert!(security_error(&e).is_a("AuthenticationException"));
}

#[rstest]
fn testAuthenticateWithTokenWithoutDelimiter(setup: Setup) {
    let request = with_cookie("invalid");

    let Err(e) = setup.authenticator.authenticate(&request) else {
        panic!("an AuthenticationException");
    };

    assert!(security_error(&e).is_a("AuthenticationException"));
}

/// `provideUnsupportedReasons()`.
#[rstest]
#[case::no_cookie(
    create("/"),
    Some(false),
    &["the request has no \"_remember_me_cookie\" cookie"]
)]
#[case::empty_cookie(
    with_cookie(""),
    Some(false),
    &["the \"_remember_me_cookie\" cookie is empty or not a scalar"]
)]
#[case::array_cookie(
    with_cookie_value(Value::Array(PhpArray::from_iter([("a", Value::from("b"))]))),
    Some(false),
    &["the \"_remember_me_cookie\" cookie is empty or not a scalar"]
)]
#[case::cookie_being_cleared(
    {
        let request = with_cookie("rememberme");
        let cookie = Cookie::new("_remember_me_cookie", Options::default()).unwrap();
        request.with_mut(|r| r.attributes_mut().set(COOKIE_ATTR_NAME, CookieObject::value(cookie)));
        request
    },
    Some(false),
    &["the \"_remember_me_cookie\" cookie is being cleared by this request"]
)]
#[case::supported(with_cookie("rememberme"), None, &[])]
fn testUnsupportedReasons(
    setup: Setup,
    #[case] request: RequestHandle,
    #[case] supports: Option<bool>,
    #[case] expected_reasons: &[&str],
) {
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(supports, setup.authenticator.supports(&request).unwrap());
    assert_eq!(expected_reasons, reasons.all());
}

#[rstest]
fn testUnsupportedReasonWhenATokenIsStored(setup: Setup) {
    let user = InMemoryUser::new(Some("username"), Some("credentials"), Vec::new(), true).unwrap();
    setup
        .token_storage
        .set_token(Some(Arc::new(
            UsernamePasswordToken::new(Arc::new(user), "main", Vec::new()).unwrap(),
        )))
        .unwrap();
    let request = with_cookie("rememberme");
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(Some(false), setup.authenticator.supports(&request).unwrap());
    assert_eq!(
        vec!["a token is already stored, so the request is already authenticated"],
        reasons.all()
    );
}
