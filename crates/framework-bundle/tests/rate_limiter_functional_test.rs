//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\RateLimiterTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `RateLimiter`
//! test case (`functional_app`); `RateLimiterController` is in
//! `functional_controllers`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/RateLimiterTest.php
#![allow(non_snake_case)]

use php2rs_rustfony_framework_bundle::test::web_test_case::SharedClient;

use super::functional_app::{Case, with_test_case};
use super::functional_client::{client_of, request};
use super::functional_controllers::rate_limiter_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\RateLimiterTest";

fn with_rate_limiter(name: &str, test: impl FnOnce(&Case)) {
    symfony_http_kernel::program::declare(rate_limiter_program());
    with_test_case(CLASS, name, test);
}

/// `consumeAllTokens($client, $uri)`.
fn consume_all_tokens(client: &SharedClient, uri: &str) {
    for _ in 0..5 {
        assert_eq!((200, "ticket".to_owned()), request(client, "GET", uri));
    }
}

#[test]
fn testLimiterStateIsKeptAcrossTheRequestsOfATest() {
    with_rate_limiter("testStateIsKept", |case| {
        let client = client_of(case, "RateLimiter");

        consume_all_tokens(&client, "/tickets");

        assert_eq!(429, request(&client, "GET", "/tickets").0);
    });
}

#[test]
fn testLimiterStateIsResetWhenTheKernelIsShutDown() {
    with_rate_limiter("testStateIsReset", |case| {
        let client = client_of(case, "RateLimiter");
        consume_all_tokens(&client, "/tickets");

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        let client = client_of(case, "RateLimiter");
        assert_eq!(200, request(&client, "GET", "/tickets").0);
    });
}

#[test]
fn testLimiterStateInAnotherCachePoolIsKept() {
    with_rate_limiter("testStateInAnotherPool", |case| {
        let client = client_of(case, "RateLimiter");
        consume_all_tokens(&client, "/own-pool");

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        let client = client_of(case, "RateLimiter");
        assert_eq!(429, request(&client, "GET", "/own-pool").0);
    });
}
