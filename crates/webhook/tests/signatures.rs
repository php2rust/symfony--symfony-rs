//! The signatures and clocks of the tests, as upstream's helpers make them.
//!
//! Upstream: none

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_rustfony_webhook::hash::{hash_hmac, hash_hmac_binary};
use symfony_clock::{MockClock, SharedClock};

/// `new MockClock('@'.$now)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the optional clock argument of the constructors"
)]
pub fn clock(now: i64) -> Option<SharedClock> {
    let clock = MockClock::new(format!("@{now}").as_str(), None).expect("a clock");
    Some(Arc::new(clock))
}

/// `'sha256='.hash_hmac('sha256', $data, $secret)`.
pub fn legacy(data: &str, secret: &str) -> String {
    let hash = hash_hmac("sha256", data.as_bytes(), secret.as_bytes()).expect("a hash");
    format!("sha256={}", String::from_utf8_lossy(&hash))
}

/// `'v1,'.base64_encode(hash_hmac('sha256', $data, $secret, true))`.
pub fn standard(data: &str, secret: &str) -> String {
    let hash = hash_hmac_binary("sha256", data.as_bytes(), secret.as_bytes()).expect("a hash");
    format!("v1,{}", STANDARD.encode(hash))
}
