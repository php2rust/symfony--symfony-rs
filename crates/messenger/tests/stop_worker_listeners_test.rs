//! Upstream: symfony/messenger Tests/EventListener/StopWorkerOnCustomStopExceptionListenerTest.php Tests/EventListener/StopWorkerOnFailureLimitListenerTest.php Tests/EventListener/StopWorkerOnMemoryLimitListenerTest.php Tests/EventListener/StopWorkerOnMessageLimitListenerTest.php Tests/EventListener/StopWorkerOnTimeLimitListenerTest.php

use std::sync::Arc;

use php_value::{Value, clock};
use psr_log::{LogLevel, LoggerInterface, context};
use symfony_messenger::Envelope;
use symfony_messenger::event::{WorkerMessageFailedEvent, WorkerRunningEvent, WorkerStartedEvent};
use symfony_messenger::event_listener::{
    StopWorkerOnCustomStopExceptionListener, StopWorkerOnFailureLimitListener,
    StopWorkerOnMemoryLimitListener, StopWorkerOnMessageLimitListener,
    StopWorkerOnTimeLimitListener,
};
use symfony_messenger::exception::{HandlerFailedException, MessengerException, Throwable, thrown};

use crate::support::{
    RecordingLogger, TestException, dummy_message, plain_worker, std_class, stop_counting_worker,
};

fn logger() -> Arc<RecordingLogger> {
    Arc::new(RecordingLogger::default())
}

fn as_logger(logger: &Arc<RecordingLogger>) -> Arc<dyn LoggerInterface> {
    Arc::clone(logger) as Arc<dyn LoggerInterface>
}

/// `new class extends \Exception implements StopWorkerExceptionInterface {}`.
fn custom_stop_exception() -> Throwable {
    Arc::new(TestException {
        class: "Exception@anonymous",
        parents: &[
            "Exception",
            "Symfony\\Component\\Messenger\\Exception\\StopWorkerExceptionInterface",
        ],
        message: "",
        code: Value::Int(0),
    })
}

fn handler_failed(exceptions: Vec<Throwable>) -> Throwable {
    HandlerFailedException::from_list(Envelope::new(std_class(), Vec::new()), exceptions)
        .into_throwable()
}

fn provide_tests() -> Vec<(&'static str, Throwable, bool)> {
    let exception = || thrown("Exception", "");
    let core = || MessengerException::stop_worker().into_throwable();
    vec![
        ("it should not stop (1)", exception(), false),
        (
            "it should not stop (2)",
            handler_failed(vec![exception()]),
            false,
        ),
        (
            "it should stop with custom exception",
            custom_stop_exception(),
            true,
        ),
        ("it should stop with core exception", core(), true),
        (
            "it should stop with custom exception wrapped (1)",
            handler_failed(vec![core()]),
            true,
        ),
        (
            "it should stop with custom exception wrapped (2)",
            handler_failed(vec![exception(), core()]),
            true,
        ),
        (
            "it should stop with core exception wrapped (1)",
            handler_failed(vec![custom_stop_exception()]),
            true,
        ),
        (
            "it should stop with core exception wrapped (2)",
            handler_failed(vec![exception(), custom_stop_exception()]),
            true,
        ),
    ]
}

#[test]
fn test() {
    for (name, throwable, should_stop) in provide_tests() {
        let listener = StopWorkerOnCustomStopExceptionListener::new();
        let envelope = Envelope::new(std_class(), Vec::new());
        let failed_event = WorkerMessageFailedEvent::new(envelope, "my_receiver", throwable);
        listener.on_message_failed(&failed_event);
        let (worker, stops) = stop_counting_worker();
        let running_event = WorkerRunningEvent::new(worker, false);
        listener.on_worker_running(&running_event);
        assert_eq!(usize::from(should_stop), stops.stops(), "{name}");
    }
}

fn create_failed_event() -> WorkerMessageFailedEvent {
    let envelope = Envelope::new(dummy_message("hello"), Vec::new());
    WorkerMessageFailedEvent::new(envelope, "default", thrown("Exception", ""))
}

#[test]
fn testWorkerStopsWhenMaximumCountReached() {
    for (max, should_stop) in [(1, true), (2, true), (3, false), (4, false)] {
        let (worker, stops) = stop_counting_worker();
        let failed_event = create_failed_event();
        let running_event = WorkerRunningEvent::new(worker, false);

        let failure_limit_listener = StopWorkerOnFailureLimitListener::new(max, None).unwrap();
        // simulate three messages (of which 2 failed)
        failure_limit_listener.on_message_failed(&failed_event);
        failure_limit_listener.on_worker_running(&running_event);
        failure_limit_listener.on_worker_running(&running_event);
        failure_limit_listener.on_message_failed(&failed_event);
        failure_limit_listener.on_worker_running(&running_event);

        assert_eq!(should_stop, stops.stops() >= 1, "max {max}");
    }
}

#[test]
fn testWorkerLogsMaximumCountReachedWhenLoggerIsGiven() {
    let logger = logger();
    let event = WorkerRunningEvent::new(plain_worker(), false);

    let failure_limit_listener =
        StopWorkerOnFailureLimitListener::new(1, Some(as_logger(&logger))).unwrap();
    failure_limit_listener.on_message_failed(&create_failed_event());
    failure_limit_listener.on_worker_running(&event);

    assert_eq!(
        vec![(
            "Worker stopped due to limit of {count} failed message(s) is reached".to_owned(),
            context([("count", Value::Int(1))])
        )],
        logger.at(LogLevel::Info)
    );
}

#[test]
fn testWorkerStopsWhenMemoryLimitExceeded() {
    for (memory_usage, memory_limit, should_stop) in
        [(2048, 1024, true), (1024, 1024, false), (1024, 2048, false)]
    {
        let (worker, stops) = stop_counting_worker();
        let event = WorkerRunningEvent::new(worker, false);

        let memory_limit_listener = StopWorkerOnMemoryLimitListener::new(
            memory_limit,
            None,
            Some(Box::new(move || memory_usage)),
        );
        memory_limit_listener.on_worker_running(&event);

        assert_eq!(usize::from(should_stop), stops.stops());
    }
}

#[test]
fn testWorkerLogsMemoryExceededWhenLoggerIsGiven() {
    let logger = logger();
    let event = WorkerRunningEvent::new(plain_worker(), false);

    let memory_limit_listener =
        StopWorkerOnMemoryLimitListener::new(64, Some(as_logger(&logger)), Some(Box::new(|| 70)));
    memory_limit_listener.on_worker_running(&event);

    assert_eq!(
        vec![(
            "Worker stopped due to memory limit of {limit} bytes exceeded ({memory} bytes used)"
                .to_owned(),
            context([("limit", Value::Int(64)), ("memory", Value::Int(70))])
        )],
        logger.at(LogLevel::Info)
    );
}

#[test]
fn testWorkerStopsWhenMaximumCountExceeded() {
    for (max, should_stop) in [(1, true), (2, true), (3, true), (4, false)] {
        let (worker, stops) = stop_counting_worker();
        let event = WorkerRunningEvent::new(worker, false);

        let maximum_count_listener = StopWorkerOnMessageLimitListener::new(max, None).unwrap();
        // simulate three messages processed
        maximum_count_listener.on_worker_running(&event);
        maximum_count_listener.on_worker_running(&event);
        maximum_count_listener.on_worker_running(&event);

        assert_eq!(should_stop, stops.stops() >= 1, "max {max}");
    }
}

#[test]
fn testWorkerLogsMaximumCountExceededWhenLoggerIsGiven() {
    let logger = logger();
    let event = WorkerRunningEvent::new(plain_worker(), false);

    let maximum_count_listener =
        StopWorkerOnMessageLimitListener::new(1, Some(as_logger(&logger))).unwrap();
    maximum_count_listener.on_worker_running(&event);

    assert_eq!(
        vec![(
            "Worker stopped due to maximum count of {count} messages processed".to_owned(),
            context([("count", Value::Int(1))])
        )],
        logger.at(LogLevel::Info)
    );
}

#[test]
fn testWorkerStopsWhenTimeLimitIsReached() {
    let _clock = clock::mock_at(clock::microtime());
    let deprecations = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = Arc::clone(&deprecations);
    let logger = logger();
    let (worker, stops) = stop_counting_worker();
    let event = WorkerRunningEvent::new(worker.clone(), false);

    let timeout_listener = symfony_deprecation_contracts::with_handler(
        move |deprecation| seen.lock().unwrap().push(deprecation.message.clone()),
        || StopWorkerOnTimeLimitListener::new(1, Some(as_logger(&logger))).unwrap(),
    );
    assert_eq!(
        vec![b"Since symfony/messenger 8.1: \"Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnTimeLimitListener\" is deprecated, use the \"time_limit\" worker option instead.".to_vec()],
        *deprecations.lock().unwrap()
    );
    timeout_listener.on_worker_started(&WorkerStartedEvent::new(worker, None, 1_000_000));
    clock::sleep(2);
    timeout_listener.on_worker_running(&event);

    assert_eq!(1, stops.stops());
    assert_eq!(
        vec![(
            "Worker stopped due to time limit of {timeLimit}s exceeded".to_owned(),
            context([("timeLimit", Value::Int(1))])
        )],
        logger.at(LogLevel::Info)
    );
}
