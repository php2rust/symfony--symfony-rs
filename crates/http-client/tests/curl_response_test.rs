//! Port of Symfony\Component\HttpClient\Tests\Response\CurlResponseTest.php.
//!
//! Upstream: symfony/http-client Tests/Response/CurlResponseTest.php

use php2rs_rustfony_http_client::CurlResponse;
use php2rs_rustfony_http_client::internal::curl_client_state::CurlClientState;

/// `provideTimeoutsAboveWhatCurlAccepts()`.
const TIMEOUTS: [(&str, f64); 4] = [
    ("just above the limit", 2_147_483.648),
    ("the value suggested for the cap", 2_147_484.0),
    ("a max_duration of a year", 31_536_000.0 * 100.0),
    ("within the limit is untouched", 2_147_483.647),
];

#[test]
fn testSelectCapsTheTimeoutCurlAccepts() {
    for (name, timeout) in TIMEOUTS {
        // curl takes the timeout as milliseconds in a signed 32-bit int, so anything
        // above 2147483.647 seconds is rejected: a warning before PHP 8.5, a
        // ValueError since. Either way the request that reached select() is lost.
        assert_eq!(
            0,
            CurlResponse::select_with(&CurlClientState::new(0, 0), timeout),
            "{name}"
        );
    }
}
