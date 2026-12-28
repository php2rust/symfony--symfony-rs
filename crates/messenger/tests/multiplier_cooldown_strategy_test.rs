//! Upstream: symfony/messenger Tests/Cooldown/MultiplierCooldownStrategyTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::cooldown::{CooldownStrategyInterface, MultiplierCooldownStrategy};
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Throwable,
};
use psr_log::{LogLevel, LoggerInterface, context};
use rstest::rstest;
use symfony_clock::MockClock;

use crate::support::{RecordingLogger, std_class};

const TRANSPORT: &str = "transport";

fn mock_clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("2026-10-14 10:00:00+00:00", None).unwrap())
}

/// `new MultiplierCooldownStrategy(..., 0, null, $clock)`.
fn strategy(
    clock: &Arc<MockClock>,
    failure_threshold: i64,
    delay: i64,
    multiplier: f64,
    max_delay: i64,
) -> MultiplierCooldownStrategy {
    MultiplierCooldownStrategy::new(failure_threshold, delay, multiplier, max_delay, 0.0)
        .unwrap()
        .with_clock(Arc::clone(clock) as _)
}

fn envelope() -> Envelope {
    Envelope::new(std_class(), vec![])
}

/// `new \RuntimeException()`.
fn runtime_exception() -> Throwable {
    Arc::new(Thrown::new("RuntimeException", "", 0))
}

fn record_failure(strategy: &MultiplierCooldownStrategy, throwable: &Throwable) {
    strategy
        .record_failure(TRANSPORT, Some(&envelope()), throwable)
        .unwrap();
}

fn is_cooling_down(strategy: &MultiplierCooldownStrategy, transport: &str) -> bool {
    strategy.check_status(transport).unwrap().is_cooling_down()
}

/// The end of the cooldown, in UTC.
fn end(strategy: &MultiplierCooldownStrategy) -> Option<String> {
    strategy
        .check_status(TRANSPORT)
        .unwrap()
        .get_end()
        .map(|end| end.format("Y-m-d H:i:s.vP"))
}

#[rstest]
#[case(1, 1000, 1.0, 0, &[1, 1, 1])]
#[case(1, 1000, 2.0, 0, &[1, 2, 4, 8])]
#[case(1, 1000, 3.0, 0, &[1, 3, 9])]
#[case(3, 1000, 2.0, 0, &[1, 2, 4])]
#[case::max_hit(1, 1000, 2.0, 3000, &[1, 2, 3, 3])]
fn testCooldownDurationMultipliesUpToTheMaxDelay(
    #[case] failure_threshold: i64,
    #[case] delay: i64,
    #[case] multiplier: f64,
    #[case] max_delay: i64,
    #[case] expected_durations: &[i32],
) {
    let clock = mock_clock();
    let strategy = strategy(&clock, failure_threshold, delay, multiplier, max_delay);

    for _ in 1..failure_threshold {
        record_failure(&strategy, &runtime_exception());
        assert!(!is_cooling_down(&strategy, TRANSPORT));
    }

    for duration in expected_durations {
        record_failure(&strategy, &runtime_exception());
        clock.sleep(f64::from(*duration) - 0.001).unwrap();
        assert!(is_cooling_down(&strategy, TRANSPORT));
        clock.sleep(0.001).unwrap();
        assert!(!is_cooling_down(&strategy, TRANSPORT));
    }
}

#[test]
fn testJitterKeepsTheCooldownWithinItsRange() {
    for _ in 0..100 {
        let clock = mock_clock();
        let strategy = MultiplierCooldownStrategy::new(1, 1000, 2.0, 60000, 0.5)
            .unwrap()
            .with_clock(Arc::clone(&clock) as _);
        record_failure(&strategy, &runtime_exception());

        clock.sleep(0.499).unwrap();
        assert!(is_cooling_down(&strategy, TRANSPORT));
        clock.sleep(1.001).unwrap();
        assert!(!is_cooling_down(&strategy, TRANSPORT));
    }
}

/// `new RecoverableMessageHandlingException('Too many requests.', 0,
/// null, $retryDelay)`.
fn too_many_requests(retry_delay: i64) -> Throwable {
    MessengerException::new(
        ExceptionClass::RecoverableMessageHandling {
            retry_delay: Some(retry_delay),
            force_retry: false,
        },
        "Too many requests.",
    )
    .into()
}

/// `new HandlerFailedException($envelope, ['handler' => $throwable])`.
fn by_handler(throwable: Throwable) -> Throwable {
    HandlerFailedException::new(envelope(), vec![("handler".into(), throwable)]).into_throwable()
}

#[rstest]
#[case::longer_than_the_delay(too_many_requests(30000), 60000, "10:00:30")]
#[case::shorter_than_the_delay(too_many_requests(500), 60000, "10:00:01")]
#[case::longer_than_the_max_delay(too_many_requests(120_000), 60000, "10:01:00")]
#[case::without_max_delay(too_many_requests(120_000), 0, "10:02:00")]
#[case::asked_by_a_handler(by_handler(too_many_requests(30000)), 60000, "10:00:30")]
#[case::asked_by_a_handler_longer_than_the_max_delay(
    by_handler(too_many_requests(120_000)),
    60000,
    "10:01:00"
)]
fn testCooldownLastsAtLeastTheRetryDelayOfTheFailureUpToTheMaxDelay(
    #[case] throwable: Throwable,
    #[case] max_delay: i64,
    #[case] expected_end: &str,
) {
    let strategy = strategy(&mock_clock(), 1, 1000, 2.0, max_delay);

    record_failure(&strategy, &throwable);

    assert_eq!(
        Some(format!("2026-10-14 {expected_end}.000+00:00")),
        end(&strategy)
    );
}

#[test]
fn testStatusTellsWhenTheCooldownEnds() {
    let clock = mock_clock();
    let strategy = strategy(&clock, 1, 1000, 2.0, 60000);

    assert!(!is_cooling_down(&strategy, TRANSPORT));

    record_failure(&strategy, &runtime_exception());
    assert_eq!(
        Some("2026-10-14 10:00:01.000+00:00".to_owned()),
        end(&strategy)
    );

    clock.sleep(1.0).unwrap();
    assert!(!is_cooling_down(&strategy, TRANSPORT));
}

#[test]
fn testSuccessResetsTheFailuresInARow() {
    let strategy = strategy(&mock_clock(), 2, 1000, 2.0, 60000);

    record_failure(&strategy, &runtime_exception());
    strategy.record_success(TRANSPORT, &envelope()).unwrap();
    record_failure(&strategy, &runtime_exception());

    assert!(!is_cooling_down(&strategy, TRANSPORT));
}

#[test]
fn testFailuresDuringACooldownAreNotCounted() {
    let clock = mock_clock();
    let strategy = strategy(&clock, 1, 1000, 2.0, 60000);

    record_failure(&strategy, &runtime_exception());
    record_failure(&strategy, &runtime_exception());
    record_failure(&strategy, &runtime_exception());

    clock.sleep(1.0).unwrap();
    assert!(!is_cooling_down(&strategy, TRANSPORT));

    // the next failure is the second one in a row
    record_failure(&strategy, &runtime_exception());
    clock.sleep(1.999).unwrap();
    assert!(is_cooling_down(&strategy, TRANSPORT));
    clock.sleep(0.001).unwrap();
    assert!(!is_cooling_down(&strategy, TRANSPORT));
}

#[test]
fn testFailuresForbiddingARetryAreNotCounted() {
    let strategy = strategy(&mock_clock(), 1, 1000, 2.0, 60000);
    let unrecoverable =
        || MessengerException::new(ExceptionClass::UnrecoverableMessageHandling, "").into();

    record_failure(&strategy, &unrecoverable());
    record_failure(&strategy, &by_handler(unrecoverable()));
    assert!(!is_cooling_down(&strategy, TRANSPORT));

    let recoverable = ExceptionClass::RecoverableMessageHandling {
        retry_delay: None,
        force_retry: false,
    };
    record_failure(&strategy, &MessengerException::new(recoverable, "").into());
    assert!(is_cooling_down(&strategy, TRANSPORT));
}

#[test]
fn testRedeliveriesRejectedBeforeHandlingAreNotCounted() {
    let strategy = strategy(&mock_clock(), 1, 1000, 2.0, 60000);

    let rejected = MessengerException::new(ExceptionClass::RejectRedeliveredMessage, "");
    record_failure(&strategy, &rejected.into());

    assert!(!is_cooling_down(&strategy, TRANSPORT));
}

#[test]
fn testFetchFailuresAreCounted() {
    let strategy = strategy(&mock_clock(), 2, 1000, 2.0, 60000);
    let refused: Throwable =
        MessengerException::new(ExceptionClass::Transport, "Connection refused.").into();

    strategy.record_failure(TRANSPORT, None, &refused).unwrap();
    assert!(!is_cooling_down(&strategy, TRANSPORT));

    strategy.record_failure(TRANSPORT, None, &refused).unwrap();
    assert_eq!(
        Some("2026-10-14 10:00:01.000+00:00".to_owned()),
        end(&strategy)
    );
}

#[test]
fn testTransportsCoolDownSeparately() {
    let strategy = MultiplierCooldownStrategy::new(1, 1000, 2.0, 60000, 0.1)
        .unwrap()
        .with_clock(mock_clock());

    strategy
        .record_failure("first", Some(&envelope()), &runtime_exception())
        .unwrap();

    assert!(is_cooling_down(&strategy, "first"));
    assert!(!is_cooling_down(&strategy, "second"));
}

#[test]
fn testCooldownStartIsLogged() {
    let logger = Arc::new(RecordingLogger::default());
    let strategy = strategy(&mock_clock(), 2, 1000, 2.0, 60000)
        .with_logger(Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>));

    record_failure(&strategy, &runtime_exception());
    record_failure(&strategy, &runtime_exception());

    assert_eq!(
        vec![(
            LogLevel::Warning,
            "Transport {transport} cools down for {delay} ms after {count} failure(s) in a row."
                .to_owned(),
            context([
                ("transport", Value::from(TRANSPORT)),
                ("delay", Value::Int(1000)),
                ("count", Value::Int(2)),
            ])
        )],
        logger.records()
    );
}

#[rstest]
#[case(
    0,
    1000,
    2.0,
    0,
    0.0,
    "Failure threshold must be greater than zero: \"0\" given."
)]
#[case(1, -1, 2.0, 0, 0.0, "Delay must be greater than or equal to zero: \"-1\" given.")]
#[case(
    1,
    1000,
    0.5,
    0,
    0.0,
    "Multiplier must be greater than or equal to one: \"0.5\" given."
)]
#[case(1, 1000, 2.0, -1, 0.0, "Max delay must be greater than or equal to zero: \"-1\" given.")]
#[case(1, 1000, 2.0, 0, 1.5, "Jitter must be between 0 and 1: \"1.5\" given.")]
fn testConstructorRejectsInvalidArguments(
    #[case] failure_threshold: i64,
    #[case] delay: i64,
    #[case] multiplier: f64,
    #[case] max_delay: i64,
    #[case] jitter: f64,
    #[case] expected_message: &str,
) {
    let error =
        MultiplierCooldownStrategy::new(failure_threshold, delay, multiplier, max_delay, jitter)
            .unwrap_err();

    assert_eq!(ExceptionClass::InvalidArgument.fqcn(), error.class());
    assert_eq!(expected_message, error.message().to_string_lossy());
}
