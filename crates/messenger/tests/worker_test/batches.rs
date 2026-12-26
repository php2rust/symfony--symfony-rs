//! Full batches, which the worker processes in a dispatch of their own.
//!
//! Upstream: symfony/messenger Tests/WorkerTest.php

use super::*;

fn is_flush(envelope: &Envelope) -> bool {
    envelope.last(FlushBatchHandlersStamp::CLASS).is_some()
}

type Log = Arc<Mutex<Vec<String>>>;

/// The middleware that logs "begin" and "commit" of each dispatch.
struct LoggingTransaction(Log);

impl MiddlewareInterface for LoggingTransaction {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let name = if is_flush(&envelope) {
            "flush".to_owned()
        } else {
            text_of(envelope.get_message())
        };
        self.0.lock().unwrap().push(format!("begin {name}"));
        let envelope = stack.next().handle(envelope, stack)?;
        self.0.lock().unwrap().push(format!("commit {name}"));

        Ok(envelope)
    }
}

/// Logs "process Hey,Bob" and acks the jobs.
fn logging_process(log: &Log) -> impl Fn(&[Job]) -> Result<()> + Send + Sync + 'static {
    let log = Arc::clone(log);
    move |jobs| {
        let names: Vec<_> = jobs.iter().map(|(message, _)| text_of(message)).collect();
        log.lock()
            .unwrap()
            .push(format!("process {}", names.join(",")));
        ack_all(jobs)
    }
}

fn ack_all(jobs: &[Job]) -> Result<()> {
    for (_, ack) in jobs {
        ack.ack(Value::Null)?;
    }
    Ok(())
}

fn receiver_of(messages: &[&str]) -> Arc<DummyReceiver> {
    DummyReceiver::of(messages.iter().map(|m| vec![envelope(m)]).collect()).shared()
}

fn run(receiver: &Arc<DummyReceiver>, bus: Arc<dyn MessageBusInterface>, limit: i64) {
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(limit));
    worker_with(listed(&[receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();
}

fn messages(envelopes: &[Envelope]) -> Vec<String> {
    envelopes.iter().map(|e| text_of(e.get_message())).collect()
}

#[test]
fn testFullBatchIsProcessedInADispatchOfItsOwn() {
    let receiver = receiver_of(&["Hey", "Bob", "Joe", "Ann"]);
    let log = Log::default();
    let handled = Arc::clone(&log);
    let bus = bus_of(vec![
        Arc::new(LoggingTransaction(Arc::clone(&log))),
        handle_middleware(vec![
            create_batch_handler(logging_process(&log)).descriptor(PhpArray::new()),
            HandlerDescriptor::closure(
                move |arguments| {
                    handled
                        .lock()
                        .unwrap()
                        .push(format!("handle {}", text_arg(arguments)));
                    Ok(Value::Null)
                },
                PhpArray::new(),
            ),
        ]),
    ]);

    run(&receiver, bus, 4);

    assert_eq!(
        [
            "begin Hey",
            "handle Hey",
            "commit Hey",
            "begin Bob",
            "handle Bob",
            "commit Bob",
            "begin Joe",
            "handle Joe",
            "commit Joe",
            "begin flush",
            "process Hey,Bob,Joe",
            "commit flush",
            "begin Ann",
            "handle Ann",
            "commit Ann",
            "begin flush",
            "process Ann",
            "commit flush",
        ]
        .as_slice(),
        *log.lock().unwrap()
    );
    assert_eq!(4, receiver.get_acknowledge_count());
}

#[test]
fn testFullBatchIsNotRolledBackWhenTheMessageThatFillsItFails() {
    let receiver = receiver_of(&["Hey", "Bob", "Joe"]);
    let transaction = Arc::new(TransactionMiddleware::default());
    let pending = Arc::clone(&transaction);
    let batch_handler = create_batch_handler(move |jobs| {
        for (message, ack) in jobs {
            pending.pending.lock().unwrap().push(text_of(message));
            ack.ack(Value::Null)?;
        }
        Ok(())
    });
    let bus = bus_of(vec![
        Arc::clone(&transaction) as Middleware,
        handle_middleware(vec![
            batch_handler.descriptor(PhpArray::new()),
            HandlerDescriptor::closure(
                |arguments| {
                    if "Joe" == text_arg(arguments) {
                        return Err(thrown("RuntimeException", "Handler failed."));
                    }
                    Ok(Value::Null)
                },
                PhpArray::new(),
            ),
        ]),
    ]);

    run(&receiver, bus, 3);

    assert_eq!(
        ["Hey", "Bob", "Joe"].as_slice(),
        *transaction.committed.lock().unwrap()
    );
    assert_eq!(
        vec!["Hey", "Bob"],
        messages(&receiver.get_acknowledged_envelopes())
    );
    assert_eq!(vec!["Joe"], messages(&receiver.get_rejected_envelopes()));
}

#[test]
fn testMessagesOfAFullBatchThatFailsAreRetriedWithTheBatchHandler() {
    let receiver = receiver_of(&["Hey", "Bob", "Joe"]);
    let batch_handler = create_batch_handler(|_| Err(thrown("RuntimeException", "Batch failed.")));
    let bus = bus_of(vec![handle_middleware(vec![
        batch_handler.descriptor(PhpArray::new()),
        HandlerDescriptor::closure(|_| Ok(Value::Null), alias("other")),
    ])]);
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(3));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    let failures: Vec<_> = failures
        .lock()
        .unwrap()
        .iter()
        .map(|(envelope, _)| (text_of(envelope.get_message()), handler_names(envelope)))
        .collect();
    let other = || vec!["Closure@other".to_owned()];
    assert_eq!(
        vec![
            ("Hey".to_owned(), other()),
            ("Bob".to_owned(), other()),
            ("Joe".to_owned(), other()),
        ],
        failures
    );
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(3, receiver.get_reject_count());
}

/// Throws "Flush dispatch failed." for the first flush.
#[derive(Default)]
struct FailingFlush(std::sync::atomic::AtomicBool);

impl MiddlewareInterface for FailingFlush {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if is_flush(&envelope) && !self.0.swap(true, Ordering::SeqCst) {
            return Err(thrown("RuntimeException", "Flush dispatch failed."));
        }

        stack.next().handle(envelope, stack)
    }
}

#[test]
fn testFullBatchWhoseDispatchFailsIsFlushedAgainLater() {
    let receiver = receiver_of(&["Hey", "Bob", "Joe"]);
    let processed = Log::default();
    let seen = Arc::clone(&processed);
    let batch_handler = create_batch_handler(move |jobs| {
        for (message, ack) in jobs {
            seen.lock().unwrap().push(text_of(message));
            ack.ack(Value::Null)?;
        }
        Ok(())
    });
    let bus = bus_of(vec![
        Arc::new(FailingFlush::default()),
        handle_middleware(vec![batch_handler.descriptor(PhpArray::new())]),
    ]);

    run(&receiver, bus, 3);

    assert_eq!(["Hey", "Bob", "Joe"].as_slice(), *processed.lock().unwrap());
    assert_eq!(3, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

/// Throws "Commit failed." after each flush.
struct FailingCommit;

impl MiddlewareInterface for FailingCommit {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let envelope = stack.next().handle(envelope, stack)?;
        if is_flush(&envelope) {
            return Err(thrown("RuntimeException", "Commit failed."));
        }

        Ok(envelope)
    }
}

#[test]
fn testAcksOfAFullBatchBecomeFailuresWhenItsDispatchFails() {
    let receiver = receiver_of(&["Hey", "Bob", "Joe"]);
    let bus = bus_of(vec![
        Arc::new(FailingCommit),
        handle_middleware(vec![
            create_batch_handler(ack_all).descriptor(PhpArray::new()),
        ]),
    ]);

    run(&receiver, bus, 3);

    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(
        vec!["Hey", "Bob", "Joe"],
        messages(&receiver.get_rejected_envelopes())
    );
}

#[test]
fn testBatchHandlerWithoutTheTraitStillFlushesWhenItWants() {
    let receiver = receiver_of(&["Hey", "Bob"]);
    let log = Log::default();
    let bus = bus_of(vec![
        Arc::new(LoggingTransaction(Arc::clone(&log))),
        handle_middleware(vec![create_synchronous_batch_handler(
            2,
            logging_process(&log),
            PhpArray::new(),
        )]),
    ]);

    run(&receiver, bus, 2);

    assert_eq!(
        [
            "begin Hey",
            "commit Hey",
            "begin Bob",
            "process Hey,Bob",
            "commit Bob",
        ]
        .as_slice(),
        *log.lock().unwrap()
    );
    assert_eq!(2, receiver.get_acknowledge_count());
}
