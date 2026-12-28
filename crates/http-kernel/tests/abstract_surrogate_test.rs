//! Port of Symfony\Component\HttpKernel\Tests\HttpCache\AbstractSurrogateTest.php.
//! The private `generateBodyEvalBoundary()` is public in the port.
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/AbstractSurrogateTest.php

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_http_kernel::http_cache::{AbstractSurrogate, HttpCache};

#[test]
fn testBodyEvalBoundaryIsNotDerivedFromThePreviousOne() {
    let first = AbstractSurrogate::generate_body_eval_boundary().unwrap();
    let second = AbstractSurrogate::generate_body_eval_boundary().unwrap();

    assert_eq!(HttpCache::BODY_EVAL_BOUNDARY_LENGTH, second.len());
    assert_ne!(first, second);

    // hash_algos(): `xxh128`, the hash the boundaries were made with
    let seed = base64::decode(first.as_bytes());
    let hash = twox_hash::XxHash3_128::oneshot(&seed).to_be_bytes();
    assert_ne!(base64::encode(&hash), second);
}
