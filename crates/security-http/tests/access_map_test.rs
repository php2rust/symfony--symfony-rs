//! Port of `Tests/AccessMapTest.php`.
//!
//! Upstream: symfony/security-http Tests/AccessMapTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_http::access_map::{AccessMap, AccessMapInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_kernel::exception::Throwable;

use crate::common::request;

/// `createMock(RequestMatcherInterface::class)` expecting one
/// `matches($request)` call.
#[derive(Debug)]
struct MockRequestMatcher {
    matches: bool,
    calls: AtomicUsize,
}

impl RequestMatcherInterface for MockRequestMatcher {
    fn matches(&self, _request: &mut Request) -> Result<bool, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.matches)
    }
}

fn get_request_matcher(matches: bool) -> Arc<MockRequestMatcher> {
    Arc::new(MockRequestMatcher {
        matches,
        calls: AtomicUsize::new(0),
    })
}

fn roles(role: &str) -> PhpArray {
    PhpArray::list([Value::from(role)])
}

#[test]
fn testReturnsFirstMatchedPattern() {
    let request = request();
    let request_matcher1 = get_request_matcher(false);
    let request_matcher2 = get_request_matcher(true);

    let mut map = AccessMap::new();
    map.add(
        Some(request_matcher1.clone()),
        roles("ROLE_ADMIN"),
        Some("http"),
    );
    map.add(
        Some(request_matcher2.clone()),
        roles("ROLE_USER"),
        Some("https"),
    );

    assert_eq!(
        (Some(roles("ROLE_USER")), Some("https".to_owned())),
        map.get_patterns(&request).unwrap()
    );
    assert_eq!(1, request_matcher1.calls.load(Ordering::SeqCst));
    assert_eq!(1, request_matcher2.calls.load(Ordering::SeqCst));
}

#[test]
fn testReturnsEmptyPatternIfNoneMatched() {
    let request = request();
    let request_matcher = get_request_matcher(false);

    let mut map = AccessMap::new();
    map.add(
        Some(request_matcher.clone()),
        roles("ROLE_USER"),
        Some("https"),
    );

    assert_eq!((None, None), map.get_patterns(&request).unwrap());
    assert_eq!(1, request_matcher.calls.load(Ordering::SeqCst));
}
