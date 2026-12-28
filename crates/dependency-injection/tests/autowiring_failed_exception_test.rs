//! Tests/Exception/AutowiringFailedExceptionTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's. The closure that throws `\Exception('boo')` is a
//! [`LazyMessage::fallible`] callback that returns an error with that
//! message.
//!
//! Upstream: symfony/dependency-injection Tests/Exception/AutowiringFailedExceptionTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_dependency_injection::exception::LazyMessage;
use php2rs_rustfony_dependency_injection::{Error, ErrorKind};

#[test]
fn testGetMessageCallbackWhenMessageIsNotANotClosure() {
    let exception = Error::autowiring_failed(
        "App\\DummyService",
        "Cannot autowire service \"App\\DummyService\": argument \"$email\" of method \"__construct()\" is type-hinted \"string\", you should configure its value explicitly.",
    );

    assert!(exception.message_callback().is_none());
}

#[test]
fn testLazyness() {
    let counter = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&counter);
    let exception = Error::autowiring_failed_lazy(
        "App\\DummyService",
        LazyMessage::fallible(move || {
            calls.fetch_add(1, Ordering::SeqCst);

            Err(Error::new(ErrorKind::Other("Exception".to_owned()), "boo"))
        }),
    );

    assert_eq!(0, counter.load(Ordering::SeqCst));

    assert_eq!("boo", exception.message());
    assert_eq!(1, counter.load(Ordering::SeqCst));

    assert_eq!("boo", exception.message());
    assert_eq!(1, counter.load(Ordering::SeqCst));
}
