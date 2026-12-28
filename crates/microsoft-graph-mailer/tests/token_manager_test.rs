//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Tests\TokenManagerTest.php.
//!
//! The tests read the global clock (`new DatePoint()`), so each one holds
//! the clock's test lock (`ClockSensitiveTrait`).
//!
//! Upstream: symfony/microsoft-graph-mailer Tests/TokenManagerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value, vars};
use php2rs_rustfony_microsoft_graph_mailer::{TokenManager, TokenManagerInterface};
use symfony_clock::test::ClockSensitiveTrait;
use symfony_clock::{Clock, MockClock};
use symfony_http_client::MockResponse;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::test::api::{at, callback_client, json_response, string_of};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;

/// `new TokenManager('graph', 'auth', 'tenant', 'client', 'key', $client)`.
fn manager(client: SharedHttpClient) -> TokenManager {
    TokenManager::new("graph", "auth", "tenant", "client", "key", client)
}

/// `new JsonMockResponse(['access_token' => $token, 'expires_in' => 3599])`.
fn token_response(token: &str) -> Returned {
    let mut body = PhpArray::new();
    body.insert("access_token", Value::from(token));
    body.insert("expires_in", Value::from(3599));
    json_response(&Value::Array(body), 200)
}

/// A client that answers `t1`, `t2`, ..., and counts the requests.
fn counting_client() -> (SharedHttpClient, Arc<AtomicUsize>) {
    let counter = Arc::new(AtomicUsize::new(0));
    let calls = counter.clone();
    let client = callback_client(move |_, _, _| {
        let n = calls.fetch_add(1, Ordering::SeqCst) + 1;
        token_response(&format!("t{n}"))
    });
    (client, counter)
}

#[test]
fn testTokenRetrieved() {
    let _clock = ClockSensitiveTrait::before_test();
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://auth/tenant/oauth2/v2.0/token", url);

        let body = vars::parse_str(string_of(at(options, "body")).as_bytes());
        assert_eq!(&Value::from("client"), at(&body, "client_id"));
        assert_eq!(&Value::from("key"), at(&body, "client_secret"));
        assert_eq!(&Value::from("https://graph/.default"), at(&body, "scope"));
        assert_eq!(&Value::from("client_credentials"), at(&body, "grant_type"));

        token_response("ACCESSTOKEN")
    });

    manager(client).get_token().expect("a token");
}

#[test]
fn testTokenCached() {
    let _clock = ClockSensitiveTrait::before_test();
    let (client, counter) = counting_client();

    let manager = manager(client);
    assert_eq!("t1", manager.get_token().expect("a token"));
    assert_eq!("t1", manager.get_token().expect("a token"));

    assert_eq!(1, counter.load(Ordering::SeqCst));
}

#[test]
fn testTokenExpired() {
    let _clock = ClockSensitiveTrait::before_test();
    let (client, counter) = counting_client();
    let mock = |now: &str| Arc::new(MockClock::new(now, None).expect("a clock"));

    Clock::set(mock("2025-07-31 11:00"));
    let manager = manager(client);
    assert_eq!("t1", manager.get_token().expect("a token"));
    Clock::set(mock("2025-07-31 11:30"));
    assert_eq!("t1", manager.get_token().expect("a token"));
    Clock::set(mock("2025-07-31 12:00"));
    assert_eq!("t2", manager.get_token().expect("a token"));

    assert_eq!(2, counter.load(Ordering::SeqCst));
}

#[test]
fn testNonSuccessCodeThrown() {
    let _clock = ClockSensitiveTrait::before_test();
    let client = callback_client(|_, _, _| {
        let mut info = PhpArray::new();
        info.insert("http_code", Value::from(503));
        Returned::from(MockResponse::new("", info))
    });

    let error = manager(client)
        .get_token()
        .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(error.message().starts_with("Unable to authenticate"));
}
