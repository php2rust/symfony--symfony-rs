//! Port of `Tests/Authenticator/FormLoginAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/FormLoginAuthenticatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::object::StdClass;
use php_value::{Handle, PhpArray, PhpObject, PhpString, Value, php_array};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::{Throwable, instance_of, message_of};
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_http::authentication::AuthenticatorInterface;
use symfony_security_http::authenticator::FormLoginAuthenticator;
use symfony_security_http::authenticator::form_login_authenticator::UserProviderRef;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::{
    PasswordUpgradeBadge, UserBadge, csrf_token_badge, password_upgrade_badge,
};
use symfony_security_http::authenticator::passport::credentials::{
    PasswordCredentials, password_credentials,
};
use symfony_security_http::http_utils::HttpUtils;

use crate::common::{StubFailureHandler, StubSuccessHandler, post_request, security_error};
use crate::fixtures::PasswordUpgraderProvider;

const BAD_REQUEST: &str = "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException";

/// `new InMemoryUserProvider(['test' => ['password' => 's$cr$t']])`.
#[fixture]
fn user_provider() -> UserProviderRef {
    Arc::new(in_memory_provider())
}

pub(crate) fn in_memory_provider() -> InMemoryUserProvider {
    InMemoryUserProvider::new(&php_array!["test" => php_array!["password" => "s$cr$t"]]).unwrap()
}

/// `setUpAuthenticator($options)`.
fn authenticator(user_provider: UserProviderRef, options: &PhpArray) -> FormLoginAuthenticator {
    FormLoginAuthenticator::new(
        Arc::new(HttpUtils::new(None, None, None, None)),
        user_provider,
        Arc::new(StubSuccessHandler),
        Arc::new(StubFailureHandler),
        options,
    )
}

fn authenticate(
    user_provider: UserProviderRef,
    options: &PhpArray,
    parameters: PhpArray,
) -> Result<Passport, Throwable> {
    let request = post_request("/login_check", parameters);
    authenticator(user_provider, options).authenticate(&request)
}

fn post_only(post_only: bool) -> PhpArray {
    php_array!["post_only" => post_only]
}

fn assert_bad_credentials(result: Result<Passport, Throwable>, message: &str) {
    let e = result.expect_err("a BadCredentialsException");
    let error = security_error(&e);
    assert!(error.is_a("BadCredentialsException"), "{error:?}");
    assert_eq!(message, error.message);
}

fn assert_bad_request(result: Result<Passport, Throwable>, message: &str) {
    let e = result.expect_err("a BadRequestHttpException");
    assert!(instance_of(&*e, BAD_REQUEST), "{e:?}");
    assert_eq!(message, message_of(&*e).to_string_lossy());
}

#[rstest]
fn testHandleWhenUsernameEmpty(user_provider: UserProviderRef) {
    let result = authenticate(
        user_provider,
        &PhpArray::new(),
        php_array!["_username" => "", "_password" => "s$cr$t"],
    );

    assert_bad_credentials(result, "The key \"_username\" must be a non-empty string.");
}

#[rstest]
fn testHandleWhenPasswordEmpty(user_provider: UserProviderRef) {
    let result = authenticate(
        user_provider,
        &PhpArray::new(),
        php_array!["_username" => "foo", "_password" => ""],
    );

    assert_bad_credentials(result, "The key \"_password\" must be a non-empty string.");
}

#[rstest]
#[case::too_long(UserBadge::MAX_USERNAME_LENGTH + 1, false)]
#[case::fits(UserBadge::MAX_USERNAME_LENGTH - 1, true)]
fn testHandleWhenUsernameLength(
    user_provider: UserProviderRef,
    #[case] length: usize,
    #[case] ok: bool,
) {
    let result = authenticate(
        user_provider,
        &PhpArray::new(),
        php_array!["_username" => "x".repeat(length), "_password" => "s$cr$t"],
    );

    if ok {
        assert!(result.is_ok());
    } else {
        assert_bad_credentials(result, "Username too long.");
    }
}

#[rstest]
fn testHandleNonStringUsernameWithArray(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    let result = authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => PhpArray::new()],
    );

    assert_bad_request(
        result,
        "The key \"_username\" must be a string, \"array\" given.",
    );
}

#[rstest]
fn testHandleNonStringUsernameWithInt(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    let result = authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => 42],
    );

    assert_bad_request(
        result,
        "The key \"_username\" must be a string, \"integer\" given.",
    );
}

#[rstest]
fn testHandleNonStringUsernameWithObject(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    let result = authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => StdClass::object(PhpArray::new())],
    );

    assert_bad_request(
        result,
        "The key \"_username\" must be a string, \"object\" given.",
    );
}

/// `$this->createMock(DummyUserClass::class)` whose `__toString()` returns
/// `$string`, counting the calls.
#[derive(Debug)]
struct ToString {
    string: &'static str,
    calls: Arc<AtomicUsize>,
}

impl PhpObject for ToString {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Tests\\Authenticator\\DummyUserClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Some(PhpString::from(self.string))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[rstest]
fn testHandleNonStringUsernameWithToString(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let username = Value::new_object(ToString {
        string: "someUsername",
        calls: Arc::clone(&calls),
    });

    authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => username, "_password" => "s$cr$t"],
    )
    .unwrap();

    assert_eq!(1, calls.load(Ordering::SeqCst));
}

#[rstest]
fn testHandleNonStringPasswordWithArray(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    let result = authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => "foo", "_password" => PhpArray::new()],
    );

    assert_bad_request(
        result,
        "The key \"_password\" must be a string, \"array\" given.",
    );
}

#[rstest]
fn testHandleNonStringPasswordWithToString(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    let password = Value::new_object(ToString {
        string: "s$cr$t",
        calls: Arc::default(),
    });

    let passport = authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => "foo", "_password" => password],
    )
    .unwrap();

    let credentials = passport
        .badge::<PasswordCredentials>(password_credentials::CLASS)
        .unwrap();
    assert_eq!("s$cr$t", credentials.get_password().unwrap());
}

fn assert_bad_csrf_token(user_provider: UserProviderRef, post: bool, token: Value, kind: &str) {
    let result = authenticate(
        user_provider,
        &post_only(post),
        php_array!["_username" => "foo", "_password" => "bar", "_csrf_token" => token],
    );

    assert_bad_request(
        result,
        &format!("The key \"_csrf_token\" must be a string, \"{kind}\" given."),
    );
}

#[rstest]
fn testHandleNonStringCsrfTokenWithArray(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    assert_bad_csrf_token(user_provider, post, Value::from(PhpArray::new()), "array");
}

#[rstest]
fn testHandleNonStringCsrfTokenWithInt(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    assert_bad_csrf_token(user_provider, post, Value::from(42), "integer");
}

#[rstest]
fn testHandleNonStringCsrfTokenWithObject(
    user_provider: UserProviderRef,
    #[values(true, false)] post: bool,
) {
    assert_bad_csrf_token(
        user_provider,
        post,
        StdClass::object(PhpArray::new()),
        "object",
    );
}

#[rstest]
fn testCsrfProtection(user_provider: UserProviderRef) {
    let passport = authenticate(
        user_provider,
        &php_array!["enable_csrf" => true],
        php_array!["_username" => "wouter", "_password" => "s$cr$t"],
    )
    .unwrap();

    assert!(passport.has_badge(csrf_token_badge::CLASS));
}

#[test]
fn testUpgradePassword() {
    let user_provider: UserProviderRef = Arc::new(PasswordUpgraderProvider(in_memory_provider()));

    let passport = authenticate(
        user_provider,
        &PhpArray::new(),
        php_array!["_username" => "wouter", "_password" => "s$cr$t"],
    )
    .unwrap();

    assert!(passport.has_badge(password_upgrade_badge::CLASS));
    let badge = passport
        .badge::<PasswordUpgradeBadge>(password_upgrade_badge::CLASS)
        .unwrap();
    assert_eq!("s$cr$t", badge.get_and_erase_plaintext_password().unwrap());
}

#[rstest]
#[case::json("application/json", false)]
#[case::form("application/x-www-form-urlencoded", true)]
fn testSupportsFormOnly(
    user_provider: UserProviderRef,
    #[case] content_type: &str,
    #[case] should_support: bool,
) {
    let mut request = Request::new(Parameters::default()).unwrap();
    request
        .headers_mut()
        .set(b"CONTENT_TYPE", content_type, true)
        .unwrap();
    request
        .server_mut()
        .set("REQUEST_URI", Value::from("/login_check"));
    request.set_method("POST");
    let request: RequestHandle = Handle::new(request);

    let authenticator = authenticator(user_provider, &php_array!["form_only" => true]);

    assert_eq!(
        Some(should_support),
        authenticator.supports(&request).unwrap()
    );
}
