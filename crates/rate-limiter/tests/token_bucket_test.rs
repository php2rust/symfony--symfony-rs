//! Upstream: symfony/rate-limiter Tests/Policy/TokenBucketTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_rustfony_rate_limiter::policy::rate::Rate;
use php2rs_rustfony_rate_limiter::policy::token_bucket::TokenBucket;
use php2rs_rustfony_rate_limiter::state_classes::StateClasses;
use php2rs_rustfony_rate_limiter::{State, php};

use crate::support::{assert_rejected, gadget_payload};

#[test]
fn testBurstSizeIsCappedToWhatSerializationCanStore() {
    let mut bucket =
        TokenBucket::new("test", i64::MAX, Rate::per_second(10).unwrap(), None).unwrap();

    assert_eq!(
        TokenBucket::MAX_BURST_SIZE,
        bucket.get_available_tokens(php::microtime()).unwrap()
    );
}

#[test]
fn testCappedBurstSizeRoundTripsThroughSerialization() {
    let mut bucket =
        TokenBucket::new("test", i64::MAX, Rate::per_second(10).unwrap(), None).unwrap();
    bucket.set_tokens(TokenBucket::MAX_BURST_SIZE - 5);

    let data = serialize(&Value::Object(Arc::new(bucket) as State as _));
    let restored = StateClasses::new().unserialize(data.as_bytes()).unwrap();
    let object: &dyn php2rs_compatibility_tools::value::PhpObject = &*restored;
    let mut restored = object.downcast_ref::<TokenBucket>().unwrap().clone();
    let timer = restored.get_timer();

    assert_eq!(
        TokenBucket::MAX_BURST_SIZE - 5,
        restored.get_available_tokens(timer).unwrap()
    );
}

#[test]
fn testUnserializeRejectsObjectInTypedIdProperty() {
    let payload = gadget_payload(
        TokenBucket::CLASS,
        "Symfony\\Component\\RateLimiter\\Tests\\Policy\\TokenBucketTestToStringGadget",
        &[
            ("tokens", Value::Int(0)),
            ("timer", Value::Float(0.0)),
            ("burstSize", Value::Int(10)),
            ("rate", Value::from("PT1M-10")),
        ],
    );

    assert_rejected(&payload);
}
