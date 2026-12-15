//! Port of Symfony\Component\Security\Http\Tests\AccessToken\OAuth2\OAuth2TokenHandlerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/OAuth2/OAuth2TokenHandlerTest.php

use std::sync::{Arc, Mutex};

use php_value::{Key, PhpArray, PhpObject, Value};
use rstest::rstest;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;
use symfony_security_core::user::OAuth2User;
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::access_token::oauth2::Oauth2TokenHandler;

/// `new MockResponse($body, $info)`.
fn response(body: &str, info: &[(&str, Value)]) -> Arc<MockResponse> {
    let mut array = PhpArray::new();
    for (name, value) in info {
        array.insert(*name, value.clone());
    }
    MockResponse::new(body, array)
}

/// `new Oauth2TokenHandler(new MockHttpClient([$response]))`.
fn handler(response: Arc<MockResponse>) -> Oauth2TokenHandler {
    Oauth2TokenHandler::new(
        Arc::new(MockHttpClient::with_factory(ResponseFactory::response(
            response,
        ))),
        None,
    )
}

/// `json_encode($claims, \JSON_THROW_ON_ERROR)`.
fn json(claims: &[(&str, Value)]) -> String {
    let mut array = PhpArray::new();
    for (name, value) in claims {
        array.insert(*name, value.clone());
    }
    php_value::json::encode(&Value::Array(array), 0, 512)
        .unwrap()
        .json
        .unwrap()
}

/// `expectException(BadCredentialsException::class)` and
/// `expectExceptionMessage('Invalid credentials.')`.
fn assert_invalid_credentials(result: Result<impl std::fmt::Debug, Error>) {
    let e = result.unwrap_err();
    assert!(e.is_a("BadCredentialsException"));
    assert!(e.message.contains("Invalid credentials."));
}

#[rstest]
#[case::the_caller_is_refused(response("{\"error\":\"invalid_client\"}", &[("http_code", Value::Int(401))]))]
#[case::the_server_is_down(response("", &[("http_code", Value::Int(503))]))]
#[case::the_server_is_unreachable(response("", &[("error", Value::from("Could not resolve host: authorization-server.example.com"))]))]
#[case::the_body_is_not_json(response("<html>Bad Gateway</html>", &[]))]
#[case::the_body_is_empty(response("", &[]))]
#[case::the_body_is_not_an_object(response("\"nope\"", &[]))]
fn testTurnsAnErrorOfTheAuthorizationServerIntoBadCredentials(#[case] response: Arc<MockResponse>) {
    assert_invalid_credentials(handler(response).get_user_badge_from("a-secret-token"));
}

#[rstest]
#[case::inactive(&[("active", Value::Bool(false)), ("sub", Value::from("jdoe"))])]
#[case::missing(&[("sub", Value::from("jdoe"))])]
#[case::stringly_typed_false(&[("active", Value::from("false")), ("sub", Value::from("jdoe"))])]
#[case::stringly_typed_true(&[("active", Value::from("true")), ("sub", Value::from("jdoe"))])]
#[case::the_number_one(&[("active", Value::Int(1)), ("sub", Value::from("jdoe"))])]
#[case::no(&[("active", Value::from("no")), ("sub", Value::from("jdoe"))])]
#[case::not_a_boolean_at_all(&[("active", Value::from("bogus")), ("sub", Value::from("jdoe"))])]
fn testRejectsATokenTheServerDoesNotReportAsActive(#[case] claims: &[(&str, Value)]) {
    let client = response(&json(claims), &[]);

    assert_invalid_credentials(handler(client).get_user_badge_from("a-secret-token"));
}

#[rstest]
#[case::a_boolean_true(Value::Bool(true), Some(true))]
#[case::a_boolean_false(Value::Bool(false), Some(false))]
#[case::a_stringly_typed_true(Value::from("true"), Some(true))]
#[case::a_stringly_typed_false(Value::from("false"), Some(false))]
#[case::no(Value::from("no"), Some(false))]
#[case::off(Value::from("off"), Some(false))]
#[case::anything_else(Value::from("maybe"), None)]
fn testOnlyKeepsARecognizableBooleanForTheVerifiedClaims(
    #[case] value: Value,
    #[case] expected: Option<bool>,
) {
    let claims = [
        ("active", Value::Bool(true)),
        ("sub", Value::from("jdoe")),
        ("email_verified", value),
    ];
    let client = response(&json(&claims), &[]);

    let badge = handler(client)
        .get_user_badge_from("a-secret-token")
        .unwrap();
    let user = (badge.get_user_loader().unwrap())(
        &badge.get_user_identifier().unwrap(),
        badge.get_attributes(),
    )
    .unwrap()
    .unwrap();
    let user = (&*user as &dyn PhpObject)
        .downcast_ref::<OAuth2User>()
        .unwrap();

    assert_eq!(
        expected.map_or(Value::Null, Value::Bool),
        user.additional_claims
            .get(&Key::from("emailVerified"))
            .cloned()
            .unwrap_or(Value::Null)
    );
}

#[rstest]
fn testIntrospectionDoesNotFollowRedirects() {
    // the options are asserted after the call: the handler turns every
    // exception the response factory raises into a BadCredentialsException,
    // a failed assertion included
    let request_options = Arc::new(Mutex::new(PhpArray::new()));
    let recorded = Arc::clone(&request_options);
    let client = MockHttpClient::with_factory(ResponseFactory::callback(
        move |_: &str, _: &[u8], options: &PhpArray| {
            *recorded.lock().unwrap() = options.clone();

            let mut headers = PhpArray::new();
            headers.insert(
                "location",
                Value::from("https://other.example.com/introspect"),
            );
            let mut info = PhpArray::new();
            info.insert("http_code", Value::Int(307));
            info.insert("response_headers", Value::Array(headers));
            Ok(MockResponse::new("", info).into())
        },
    ));

    let result =
        Oauth2TokenHandler::new(Arc::new(client), None).get_user_badge_from("a-secret-token");
    assert!(
        result.is_err_and(|e| e.is_a("BadCredentialsException")),
        "A BadCredentialsException should have been thrown."
    );

    assert_eq!(
        Some(&Value::Int(0)),
        request_options
            .lock()
            .unwrap()
            .get(&Key::from("max_redirects"))
    );
}

#[rstest]
fn testGetsUserIdentifierFromOAuth2ServerResponse() {
    let access_token = "a-secret-token";
    let claims = [
        ("active", Value::Bool(true)),
        ("client_id", Value::from("l238j323ds-23ij4")),
        ("username", Value::from("jdoe")),
        ("scope", Value::from("read write dolphin")),
        ("sub", Value::from("Z5O3upPC88QrAjx00dis")),
        ("aud", Value::from("https://protected.example.net/resource")),
        ("iss", Value::from("https://server.example.com/")),
        ("exp", Value::Int(1_419_356_238)),
        ("iat", Value::Int(1_419_350_238)),
        ("extension_field", Value::from("twenty-seven")),
    ];
    let mut expected = PhpArray::new();
    for (name, value) in &claims {
        expected.insert(*name, value.clone());
    }

    let client = response(&json(&claims), &[]);

    let user_badge = handler(client).get_user_badge_from(access_token).unwrap();
    let actual_user = (user_badge.get_user_loader().unwrap())(
        &user_badge.get_user_identifier().unwrap(),
        user_badge.get_attributes(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        "Z5O3upPC88QrAjx00dis",
        user_badge.get_user_identifier().unwrap()
    );
    assert!(
        Value::Array(expected.clone())
            .identical(&Value::Array(user_badge.get_attributes().unwrap().clone()))
    );
    assert!(
        (&*actual_user as &dyn PhpObject)
            .downcast_ref::<OAuth2User>()
            .is_some()
    );
    assert_eq!("Z5O3upPC88QrAjx00dis", actual_user.get_user_identifier());
}
