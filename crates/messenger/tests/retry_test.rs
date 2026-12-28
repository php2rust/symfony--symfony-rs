//! Upstream: symfony/messenger Tests/Retry/MultiplierRetryStrategyTest.php

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{RedeliveryStamp, stamp};

use crate::support::std_class;

fn redelivered(retries: i64) -> Envelope {
    Envelope::new(
        std_class(),
        vec![stamp(RedeliveryStamp::new(retries, None))],
    )
}

fn strategy(max_retries: i64) -> MultiplierRetryStrategy {
    MultiplierRetryStrategy::new(max_retries, 1000, 1.0, 0, 0.1).unwrap()
}

#[test]
fn testIsRetryable() {
    assert!(strategy(3).is_retryable(&redelivered(0), None));
}

#[test]
fn testIsNotRetryable() {
    assert!(!strategy(3).is_retryable(&redelivered(3), None));
}

#[test]
fn testIsNotRetryableWithZeroMax() {
    assert!(!strategy(0).is_retryable(&redelivered(0), None));
}

#[test]
fn testIsRetryableWithNoStamp() {
    assert!(strategy(3).is_retryable(&Envelope::new(std_class(), vec![]), None));
}

#[test]
fn testGetWaitTime() {
    // delay, multiplier, maxDelay, retries, expectedDelay
    let cases: [(i64, f64, i64, i64, i64); 18] = [
        (1000, 1.0, 5000, 0, 1000),
        (1000, 1.0, 5000, 1, 1000),
        (1000, 1.0, 5000, 2, 1000),
        (1000, 2.0, 10000, 0, 1000),
        (1000, 2.0, 10000, 1, 2000),
        (1000, 2.0, 10000, 2, 4000),
        (1000, 2.0, 10000, 3, 8000),
        (1000, 2.0, 10000, 4, 10000), // max hit
        (1000, 2.0, 0, 4, 16000),     // no max
        (1000, 3.0, 10000, 0, 1000),
        (1000, 3.0, 10000, 1, 3000),
        (1000, 3.0, 10000, 2, 9000),
        (1000, 1.0, 500, 0, 500), // max hit immediately
        // never a delay
        (0, 2.0, 10000, 0, 0),
        (0, 2.0, 10000, 1, 0),
        // Float delay
        (1000, 1.5555, 5000, 0, 1000),
        (1000, 1.5555, 5000, 1, 1556),
        (1000, 1.5555, 5000, 2, 2420),
    ];
    for (delay, multiplier, max_delay, previous_retries, expected_delay) in cases {
        let strategy = MultiplierRetryStrategy::new(10, delay, multiplier, max_delay, 0.0).unwrap();
        assert_eq!(
            expected_delay,
            strategy
                .get_waiting_time(&redelivered(previous_retries), None)
                .unwrap(),
            "{delay} {multiplier} {max_delay} {previous_retries}"
        );
    }
}

#[test]
fn testGetWaitTimeWithOverflowingDelay() {
    let strategy = MultiplierRetryStrategy::new(512, i64::MAX, 2.0, 0, 1.0).unwrap();
    assert_eq!(
        i64::MAX,
        strategy.get_waiting_time(&redelivered(10), None).unwrap()
    );
}

#[test]
fn testJitter() {
    let cases: [(f64, i64, i64); 11] = [
        (1.0, 0, 2000),
        (0.9, 100, 1900),
        (0.8, 200, 1800),
        (0.7, 300, 1700),
        (0.6, 400, 1600),
        (0.5, 500, 1500),
        (0.4, 600, 1400),
        (0.3, 700, 1300),
        (0.2, 800, 1200),
        (0.1, 900, 1100),
        (0.0, 1000, 1000),
    ];
    for (jitter, max_min, max_max) in cases {
        let strategy = MultiplierRetryStrategy::new(3, 1000, 1.0, 0, jitter).unwrap();
        let envelope = Envelope::new(std_class(), vec![]);
        let (mut min, mut max) = (1000, 1000);
        for _ in 0..100 {
            let delay = strategy.get_waiting_time(&envelope, None).unwrap();
            min = min.min(delay);
            max = max.max(delay);
        }
        assert!(min >= max_min, "{jitter}: {min}");
        assert!(max <= max_max, "{jitter}: {max}");
    }
}
