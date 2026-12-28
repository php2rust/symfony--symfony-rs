//! Port of Symfony\Component\HttpClient\Tests\Internal\CurlClientStateTest.php.
//!
//! Upstream: symfony/http-client Tests/Internal/CurlClientStateTest.php

use php2rs_rustfony_http_client::internal::curl_client_state::CurlClientState;

#[test]
fn testOriginKeyFormat() {
    assert_eq!(
        "http://127.0.0.1:8057",
        CurlClientState::origin_key("http", "127.0.0.1", Some(8057))
    );
    assert_eq!(
        "http://127.0.0.1:8057",
        CurlClientState::origin_key("http:", "127.0.0.1", Some(8057))
    );
    assert_eq!(
        "https://example.com:443",
        CurlClientState::origin_key("https", "example.com", Some(443))
    );
    assert_eq!(
        "http://example.com:80",
        CurlClientState::origin_key("http", "example.com", Some(80))
    );
    assert_eq!(
        "http://example.com:80",
        CurlClientState::origin_key("http", "EXAMPLE.com", Some(80))
    );
    assert_eq!(
        "http://example.com:80",
        CurlClientState::origin_key("HTTP", "example.com", Some(80))
    );
    assert_eq!(
        "http://example.com:80",
        CurlClientState::origin_key("http", "example.com", None)
    );
    assert_eq!(
        "https://example.com:443",
        CurlClientState::origin_key("https", "example.com", None)
    );
}

#[test]
fn testResetClearsNtlmRequiresFreshConnection() {
    let state = CurlClientState::new(6, 0);
    state
        .lock()
        .ntlm_requires_fresh_connection
        .push("http://example.com:80".to_owned());

    state.reset(false);

    assert_eq!(
        Vec::<String>::new(),
        state.lock().ntlm_requires_fresh_connection
    );
}
