//! Port of `Tests/Authenticator/JsonLoginAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/JsonLoginAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::JsonLoginAuthenticator;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::authenticator::passport::credentials::{
    PasswordCredentials, password_credentials,
};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Content, Create, Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::{instance_of, message_of};
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_translation::{ArrayLoader, Translator};

use crate::common::{
    authentication_methods, collect_unsupported_reasons, create_request, security_error,
};

const BAD_REQUEST: &str = "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException";
const BAD_CREDENTIALS: &str = "BadCredentialsException";

/// `new InMemoryUserProvider()`.
#[fixture]
fn user_provider() -> Arc<InMemoryUserProvider> {
    Arc::new(InMemoryUserProvider::default())
}

/// `setUpAuthenticator($options)`.
fn set_up_authenticator(
    user_provider: Arc<InMemoryUserProvider>,
    options: &PhpArray,
) -> JsonLoginAuthenticator {
    JsonLoginAuthenticator::new(
        Arc::new(HttpUtils::new(None, None, None, None)),
        user_provider,
        None,
        None,
        options,
        None,
    )
}

/// `new Request([], [], [], [], [], ['HTTP_CONTENT_TYPE' =>
/// 'application/json'], $content)`.
fn json_request(content: Option<&str>) -> Request {
    let parameters = Parameters {
        server: php_array!["HTTP_CONTENT_TYPE" => "application/json"],
        content: content.map_or(Content::Null, |c| Content::String(PhpString::from(c))),
        ..Default::default()
    };
    Request::new(parameters).unwrap()
}

/// `provideSupportData()`.
fn support_data(case: &str) -> Request {
    let content = r#"{"username": "dunglas", "password": "foo"}"#;
    if case == "content_type" {
        return json_request(Some(content));
    }
    let parameters = Parameters {
        content: Content::String(PhpString::from(content)),
        ..Default::default()
    };
    let mut request = Request::new(parameters).unwrap();
    request.set_request_format(Some(PhpString::from("json-ld")));
    request
}

#[rstest]
#[case::content_type("content_type")]
#[case::request_format("request_format")]
fn testSupport(user_provider: Arc<InMemoryUserProvider>, #[case] case: &str) {
    let authenticator = set_up_authenticator(user_provider, &PhpArray::new());

    let request = Handle::new(support_data(case));
    assert_eq!(Some(true), authenticator.supports(&request).unwrap());
}

#[rstest]
#[case::check_path("/api/login", true)]
#[case::other_path("/login", false)]
fn testSupportsWithCheckPath(
    user_provider: Arc<InMemoryUserProvider>,
    #[case] uri: &str,
    #[case] result: bool,
) {
    let authenticator =
        set_up_authenticator(user_provider, &php_array!["check_path" => "/api/login"]);

    let request = Request::create_with(
        uri,
        Create {
            method: Some("GET".into()),
            server: php_array!["HTTP_CONTENT_TYPE" => "application/json"],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        Some(result),
        authenticator.supports(&Handle::new(request)).unwrap()
    );
}

fn password_of(authenticator: &JsonLoginAuthenticator, request: Request) -> String {
    let passport = authenticator.authenticate(&Handle::new(request)).unwrap();
    passport
        .badge::<PasswordCredentials>(password_credentials::CLASS)
        .unwrap()
        .get_password()
        .unwrap()
}

#[rstest]
fn testAuthenticate(user_provider: Arc<InMemoryUserProvider>) {
    let authenticator = set_up_authenticator(user_provider, &PhpArray::new());

    let content = r#"{"username": "dunglas", "password": "foo"}"#;
    assert_eq!(
        "foo",
        password_of(&authenticator, json_request(Some(content)))
    );
    let passport = authenticator
        .authenticate(&Handle::new(json_request(Some(content))))
        .unwrap();
    assert_eq!(vec!["pwd"], authentication_methods(&passport));
}

#[rstest]
fn testAuthenticateWithCustomPath(user_provider: Arc<InMemoryUserProvider>) {
    let authenticator = set_up_authenticator(
        user_provider,
        &php_array![
            "username_path" => "authentication.username",
            "password_path" => "authentication.password",
        ],
    );

    let request = json_request(Some(
        r#"{"authentication": {"username": "dunglas", "password": "foo"}}"#,
    ));
    assert_eq!("foo", password_of(&authenticator, request));
}

#[rstest]
#[case::string_username_parent(
    r#"{"authentication": "dunglas", "secrets": {"password": "foo"}}"#,
    "The key \"authentication.username\" must be provided"
)]
#[case::int_username_parent(
    r#"{"authentication": 1, "secrets": {"password": "foo"}}"#,
    "The key \"authentication.username\" must be provided"
)]
#[case::null_username_parent(
    r#"{"authentication": null, "secrets": {"password": "foo"}}"#,
    "The key \"authentication.username\" must be provided"
)]
#[case::string_password_parent(
    r#"{"authentication": {"username": "dunglas"}, "secrets": "foo"}"#,
    "The key \"secrets.password\" must be provided"
)]
#[case::null_password_parent(
    r#"{"authentication": {"username": "dunglas"}, "secrets": null}"#,
    "The key \"secrets.password\" must be provided"
)]
fn testAuthenticateWithCustomPathAndScalarInPlaceOfNestedData(
    user_provider: Arc<InMemoryUserProvider>,
    #[case] content: &str,
    #[case] error_message: &str,
) {
    let authenticator = set_up_authenticator(
        user_provider,
        &php_array![
            "username_path" => "authentication.username",
            "password_path" => "secrets.password",
        ],
    );

    let Err(e) = authenticator.authenticate(&Handle::new(json_request(Some(content)))) else {
        panic!("an exception");
    };

    assert!(instance_of(&*e, BAD_REQUEST), "{e:?}");
    assert!(
        message_of(&*e).to_string_lossy().contains(error_message),
        "{e:?}"
    );
}

/// The body with a username of `MAX_USERNAME_LENGTH + 1` characters.
fn too_long_username() -> String {
    format!(
        r#"{{"username": "{}", "password": "foo"}}"#,
        "x".repeat(UserBadge::MAX_USERNAME_LENGTH + 1)
    )
}

#[rstest]
#[case::invalid_json(None, "Invalid JSON.", BAD_REQUEST)]
#[case::no_username(
    Some(r#"{"usr": "dunglas", "password": "foo"}"#),
    "The key \"username\" must be provided",
    BAD_REQUEST
)]
#[case::no_password(
    Some(r#"{"username": "dunglas", "pass": "foo"}"#),
    "The key \"password\" must be provided",
    BAD_REQUEST
)]
#[case::username_not_string(
    Some(r#"{"username": 1, "password": "foo"}"#),
    "The key \"username\" must be a string.",
    BAD_REQUEST
)]
#[case::username_empty(
    Some(r#"{"username": "", "password": "foo"}"#),
    "The key \"username\" must not be empty.",
    BAD_CREDENTIALS
)]
#[case::password_not_string(
    Some(r#"{"username": "dunglas", "password": 1}"#),
    "The key \"password\" must be a string.",
    BAD_REQUEST
)]
#[case::password_empty(
    Some(r#"{"username": "dunglas", "password": ""}"#),
    "The key \"password\" must not be empty.",
    BAD_CREDENTIALS
)]
#[case::username_too_long(Some("too long"), "Username too long.", BAD_CREDENTIALS)]
fn testAuthenticateInvalid(
    user_provider: Arc<InMemoryUserProvider>,
    #[case] content: Option<&str>,
    #[case] error_message: &str,
    #[case] exception_type: &str,
) {
    let authenticator = set_up_authenticator(user_provider, &PhpArray::new());
    let too_long = too_long_username();
    let content = if content == Some("too long") {
        Some(too_long.as_str())
    } else {
        content
    };
    let request: RequestHandle = Handle::new(json_request(content));

    let Err(e) = authenticator.authenticate(&request) else {
        panic!("an exception");
    };

    if exception_type == BAD_REQUEST {
        assert!(instance_of(&*e, BAD_REQUEST), "{e:?}");
        assert!(
            message_of(&*e).to_string_lossy().contains(error_message),
            "{e:?}"
        );
    } else {
        let e = security_error(&e);
        assert!(e.is_a(exception_type), "{e:?}");
        assert!(e.message.contains(error_message), "{e:?}");
    }
}

/// `json_decode($response->getContent(), true)`.
fn error_of(authenticator: &JsonLoginAuthenticator, exception: &Error) -> Value {
    let request = Handle::new(Request::new(Parameters::default()).unwrap());
    let response = authenticator
        .on_authentication_failure(&request, exception)
        .unwrap()
        .unwrap();
    let content = response.with(|r| r.get_content().unwrap().clone());
    decode_assoc(content.as_bytes(), 512, false).unwrap()
}

#[rstest]
fn testAuthenticationFailureWithoutTranslator(user_provider: Arc<InMemoryUserProvider>) {
    let authenticator = set_up_authenticator(user_provider, &PhpArray::new());

    let error = error_of(&authenticator, &Error::new(Class::Authentication, ""));
    assert!(
        Value::Array(php_array!["error" => "An authentication exception occurred."])
            .identical(&error)
    );
}

#[rstest]
fn testAuthenticationFailureWithTranslator(user_provider: Arc<InMemoryUserProvider>) {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "array",
            Value::Array(php_array!["An authentication exception occurred." => "foo"]),
            "en",
            Some("security"),
        )
        .unwrap();

    let authenticator = set_up_authenticator(user_provider, &PhpArray::new());
    authenticator.set_translator(Arc::new(translator));

    let error = error_of(&authenticator, &Error::new(Class::Authentication, ""));
    assert!(Value::Array(php_array!["error" => "foo"]).identical(&error));
}

#[rstest]
fn testOnFailureReplacesMessageDataWithoutTranslator(user_provider: Arc<InMemoryUserProvider>) {
    let authenticator = set_up_authenticator(user_provider, &PhpArray::new());

    // The anonymous AuthenticationException subclass: its message key and
    // data.
    let exception = Error::custom_user_message(
        "Session locked after %failed_attempts% failed attempts.",
        php_array!["%failed_attempts%" => 3],
    );
    let error = error_of(&authenticator, &exception);
    assert!(
        Value::Array(php_array!["error" => "Session locked after 3 failed attempts."])
            .identical(&error)
    );
}

/// `provideUnsupportedReasons()`.
#[rstest]
#[case::not_json(
    PhpArray::new(),
    create_request("/api/login", "POST", php_array!["CONTENT_TYPE" => "text/plain"]),
    &["neither the request format \"html\" nor the \"Content-Type\" header \"text/plain\" is a JSON one"]
)]
#[case::no_content_type(
    PhpArray::new(),
    create_request("/api/login", "GET", PhpArray::new()),
    &["the request format \"html\" is not a JSON one, and the request has no \"Content-Type\" header"]
)]
#[case::other_path(
    php_array!["check_path" => "/api/login"],
    create_request("/other", "POST", php_array!["CONTENT_TYPE" => "application/json"]),
    &["the request path \"/other\" does not match the \"check_path\" option \"/api/login\""]
)]
#[case::supported(
    php_array!["check_path" => "/api/login"],
    create_request("/api/login", "POST", php_array!["CONTENT_TYPE" => "application/json"]),
    &[]
)]
fn testUnsupportedReasons(
    user_provider: Arc<InMemoryUserProvider>,
    #[case] options: PhpArray,
    #[case] request: RequestHandle,
    #[case] expected_reasons: &[&str],
) {
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(
        Some(expected_reasons.is_empty()),
        set_up_authenticator(user_provider, &options)
            .supports(&request)
            .unwrap()
    );
    assert_eq!(expected_reasons, reasons.all());
}
