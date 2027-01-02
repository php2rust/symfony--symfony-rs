//! Port of Symfony\Component\Security\Http\Tests\AccessToken\Cas\Cas2HandlerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/Cas/Cas2HandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::AccessTokenHandlerInterface;
use php2rs_rustfony_security_http::access_token::cas::Cas2Handler;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use rstest::rstest;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_core::Error;

const SUCCESS: &str = "        <cas:serviceResponse xmlns:cas='http://www.yale.edu/tp/cas'>
            <cas:authenticationSuccess>
                <cas:user>lobster</cas:user>
                <cas:proxyGrantingTicket>PGTIOU-84678-8a9d</cas:proxyGrantingTicket>
            </cas:authenticationSuccess>
        </cas:serviceResponse>";

/// `setUp()`: `Request::setTrustedHosts(['.*'])`; `tearDown()` (on drop):
/// `Request::setTrustedHosts([])`.
struct TrustedHosts;

impl Drop for TrustedHosts {
    fn drop(&mut self) {
        Request::set_trusted_hosts(Vec::<&str>::new()).unwrap();
    }
}

/// `setUp()`.
fn set_up() -> TrustedHosts {
    Request::set_trusted_hosts([".*"]).unwrap();
    TrustedHosts
}

/// `new RequestStack()` with `new Request($query)` pushed.
fn stack_with_query(query: &[(&str, &str)]) -> RequestStack {
    let mut parameters = Parameters::default();
    for (name, value) in query {
        parameters.query.insert(*name, Value::from(*value));
    }
    let stack = RequestStack::default();
    stack.push(Handle::new(Request::new(parameters).unwrap()));
    stack
}

/// `new RequestStack()` with `Request::create($uri)` pushed.
fn stack_with_uri(uri: &str) -> RequestStack {
    let stack = RequestStack::default();
    stack.push(Handle::new(Request::create(uri).unwrap()));
    stack
}

/// `new MockHttpClient([$response])`.
fn client(response: Arc<MockResponse>) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::with_factory(ResponseFactory::response(
        response,
    )))
}

fn handler(stack: RequestStack, prefix: &str, client: Arc<MockHttpClient>) -> Cas2Handler {
    Cas2Handler::new(stack, "https://www.example.com/cas", prefix, client)
}

/// `assertEquals(new UserBadge($identifier), $badge)`.
fn assert_badge(identifier: &str, badge: &UserBadge) {
    assert_eq!(
        UserBadge::new(identifier, None, None, None)
            .unwrap()
            .get_user_identifier()
            .unwrap(),
        badge.get_user_identifier().unwrap()
    );
    assert!(badge.get_user_loader().is_none());
    assert!(badge.get_attributes().is_none());
}

fn expect_error(result: Result<UserBadge, Error>) -> Error {
    match result {
        Ok(badge) => panic!("expected an exception, got {badge:?}"),
        Err(e) => e,
    }
}

#[rstest]
fn testWithValidTicket() {
    let _tear_down = set_up();
    let response = MockResponse::new(SUCCESS, PhpArray::new());
    let stack = stack_with_query(&[("ticket", "PGTIOU-84678-8a9d")]);

    let cas2_handler = handler(stack, "cas", client(response));
    let userbadge = cas2_handler
        .get_user_badge_from("PGTIOU-84678-8a9d")
        .unwrap();
    assert_badge("lobster", &userbadge);
}

#[rstest]
fn testWithInvalidTicket() {
    let _tear_down = set_up();
    let response = MockResponse::new(
        "        <cas:serviceResponse xmlns:cas='http://www.yale.edu/tp/cas'>
            <cas:authenticationFailure code=\"INVALID_TICKET\">
                Ticket ST-1856339 not recognized
            </cas:authenticationFailure>
        </cas:serviceResponse>",
        PhpArray::new(),
    );
    let stack = stack_with_query(&[("ticket", "ST-1856339")]);

    let cas2_handler = handler(stack, "cas", client(response));
    let e = expect_error(cas2_handler.get_user_badge_from("should-not-work"));
    assert!(e.is_a("AuthenticationException"));
    assert!(
        e.message
            .contains("CAS Authentication Failure: Ticket ST-1856339 not recognized")
    );
}

#[rstest]
fn testWithInvalidCasResponse() {
    let _tear_down = set_up();
    let response = MockResponse::new(
        "        <cas:serviceResponse xmlns:cas='http://www.yale.edu/tp/cas'>
        </cas:serviceResponse>",
        PhpArray::new(),
    );
    let stack = stack_with_query(&[("ticket", "ST-1856339")]);

    let cas2_handler = handler(stack, "cas", client(response));
    let e = expect_error(cas2_handler.get_user_badge_from("should-not-work"));
    assert!(e.is_a("AuthenticationException"));
    assert!(e.message.contains("Invalid CAS response."));
}

#[rstest]
fn testWithoutTicket() {
    let _tear_down = set_up();
    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::None));
    let stack = stack_with_query(&[]);

    let cas2_handler = handler(stack, "cas", http_client);
    let e = expect_error(cas2_handler.get_user_badge_from("should-not-work"));
    assert!(e.is_a("AuthenticationException"));
    assert!(e.message.contains("No ticket found in request."));
}

#[rstest]
fn testWithInvalidPrefix() {
    let _tear_down = set_up();
    let response = MockResponse::new(SUCCESS, PhpArray::new());
    let stack = stack_with_query(&[("ticket", "PGTIOU-84678-8a9d")]);

    let cas2_handler = handler(stack, "invalid-one", client(response));

    let e = expect_error(cas2_handler.get_user_badge_from("PGTIOU-84678-8a9d"));
    assert!(e.is_a("AuthenticationException"));
    assert!(e.message.contains("Invalid CAS response."));
}

#[rstest]
fn testServiceUrlIsBuiltFromCurrentRequest() {
    let _tear_down = set_up();
    Request::set_trusted_hosts(["^app\\.example$"]).unwrap();

    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        |method: &str, url: &[u8], _: &PhpArray| {
            assert_eq!("GET", method);
            let expected = [
                b"service=".as_slice(),
                &php2rs_compatibility_tools::value::url::urlencode(
                    b"https://app.example/sub/path?foo=bar",
                ),
            ]
            .concat();
            assert!(url.windows(expected.len()).any(|w| w == expected));

            Ok(MockResponse::new(
                "    <cas:serviceResponse xmlns:cas='http://www.yale.edu/tp/cas'>
        <cas:authenticationSuccess><cas:user>lobster</cas:user></cas:authenticationSuccess>
    </cas:serviceResponse>",
                PhpArray::new(),
            )
            .into())
        },
    )));

    let stack = stack_with_uri("https://app.example/sub/path?ticket=ST-1856339&foo=bar");

    let cas2_handler = handler(stack, "cas", http_client);
    assert_badge(
        "lobster",
        &cas2_handler.get_user_badge_from("ST-1856339").unwrap(),
    );
}

#[rstest]
fn testValidationDoesNotFollowRedirects() {
    let _tear_down = set_up();
    let mut headers = PhpArray::new();
    headers.insert(
        "location",
        Value::from("https://other.example.com/validate"),
    );
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(302));
    info.insert("response_headers", Value::Array(headers));
    let response = MockResponse::new("", info);

    let stack = stack_with_query(&[("ticket", "ST-1856339")]);

    let cas2_handler = handler(stack, "cas", client(Arc::clone(&response)));

    let _ = cas2_handler.get_user_badge_from("ST-1856339");

    assert_eq!(
        Some(&Value::Int(0)),
        response
            .get_request_options()
            .get(&Key::from("max_redirects"))
    );
}

#[rstest]
fn testThrowsWhenNoTrustedHostsConfigured() {
    let _tear_down = set_up();
    Request::set_trusted_hosts(Vec::<&str>::new()).unwrap();

    let stack = stack_with_query(&[("ticket", "ST-1856339")]);

    let cas2_handler = handler(
        stack,
        "cas",
        Arc::new(MockHttpClient::with_factory(ResponseFactory::None)),
    );
    let e = expect_error(cas2_handler.get_user_badge_from("ST-1856339"));
    assert!(e.is_a("LogicException"));
    assert!(
        e.message
            .contains("CAS authentication requires trusted hosts to be configured")
    );
}

#[rstest]
fn testRejectsSpoofedHost() {
    let _tear_down = set_up();
    Request::set_trusted_hosts(["^trusted\\.example$"]).unwrap();

    let stack = stack_with_uri("https://attacker.example/path?ticket=ST-1856339");

    let cas2_handler = handler(
        stack,
        "cas",
        Arc::new(MockHttpClient::with_factory(ResponseFactory::None)),
    );
    let e = expect_error(cas2_handler.get_user_badge_from("ST-1856339"));
    assert!(e.is_a("Symfony\\Component\\HttpFoundation\\Exception\\SuspiciousOperationException"));
}

const TICKET: &str = "ST-1856339-secret";

#[rstest]
fn testTransportErrorsDoNotLeakTheTicket() {
    let _tear_down = set_up();
    let error = format!(
        "Connection could not be established for \"https://www.example.com/cas?ticket={TICKET}&service=...\""
    );
    let response = MockResponse::new("", php_array!["error" => error]);
    let stack = stack_with_query(&[("ticket", TICKET)]);

    let cas2_handler = handler(stack, "cas", client(response));
    let e = expect_error(cas2_handler.get_user_badge_from(TICKET));

    assert!(e.is_authentication_exception());
    assert_eq!("The CAS validation request failed.", e.message);
    assert!(e.previous.is_none());
}

#[rstest]
fn testHttpErrorsDoNotLeakTheTicket() {
    let _tear_down = set_up();
    let response = MockResponse::new("", php_array!["http_code" => 500]);
    let stack = stack_with_query(&[("ticket", TICKET)]);

    let cas2_handler = handler(stack, "cas", client(response));
    let e = expect_error(cas2_handler.get_user_badge_from(TICKET));

    assert!(e.is_authentication_exception());
    assert_eq!(
        "The CAS validation request failed with the HTTP status code 500.",
        e.message
    );
    assert!(e.previous.is_none());
}
