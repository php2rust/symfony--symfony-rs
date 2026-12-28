//! Upstream: symfony/messenger Tests/Exception/HandlerFailedExceptionTest.php Tests/Fixtures/MyOwnException.php Tests/Fixtures/MyOwnChildException.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpString, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Throwable, WrappedExceptions, thrown,
};

use crate::support::{MY_OWN_EXCEPTION, TestException, same_exceptions, std_class};

fn envelope() -> Envelope {
    Envelope::new(std_class(), vec![])
}

fn int(i: i64) -> Key {
    Key::Int(i)
}

fn string(s: &str) -> Key {
    Key::Str(PhpString::from(s))
}

#[test]
fn testThatStringErrorCodeConvertsToInteger() {
    let exception: Throwable = Arc::new(TestException {
        class: "RuntimeException@anonymous",
        parents: &["RuntimeException", "Exception"],
        message: "test",
        code: Value::from("HY000"),
    });
    let handler_exception = HandlerFailedException::from_list(envelope(), [Arc::clone(&exception)]);
    let original_exception = &handler_exception.get_wrapped_exceptions(None, false)[0].1;

    assert_eq!(
        Value::Int(0),
        handler_exception.code(),
        "String code (HY000) converted to int must be 0"
    );
    assert_eq!(
        Value::from("HY000"),
        original_exception.code(),
        "Original exception code still with original type (string)"
    );
    assert_eq!(
        exception.code(),
        original_exception.code(),
        "Original exception code is not modified"
    );
}

use php2rs_rustfony_messenger::exception::ThrowableInterface as _;

#[test]
fn testThatNestedExceptionClassAreFound() {
    let exception = TestException::my_own("");
    let handler_exception = HandlerFailedException::from_list(
        envelope(),
        [thrown("LogicException", ""), Arc::clone(&exception)],
    );
    assert!(same_exceptions(
        &[(int(0), &exception)],
        &handler_exception.get_wrapped_exceptions(Some(MY_OWN_EXCEPTION), false)
    ));
}

#[test]
fn testThatNestedExceptionClassAreFoundWhenUsingChildException() {
    let exception = TestException::my_own_child();
    let handler_exception = HandlerFailedException::from_list(envelope(), [Arc::clone(&exception)]);
    assert!(same_exceptions(
        &[(int(0), &exception)],
        &handler_exception.get_wrapped_exceptions(Some(MY_OWN_EXCEPTION), false)
    ));
}

#[test]
fn testThatNestedExceptionClassAreNotFoundIfNotPresent() {
    let handler_exception =
        HandlerFailedException::from_list(envelope(), [thrown("LogicException", "")]);
    assert_eq!(
        0,
        handler_exception
            .get_wrapped_exceptions(Some(MY_OWN_EXCEPTION), false)
            .len()
    );
}

#[test]
fn testThatWrappedExceptionsRecursive() {
    let exception1 = thrown("LogicException", "");
    let exception2 = TestException::my_own("second");
    let exception3 = TestException::my_own("third");
    let delayed =
        DelayedMessageHandlingException::from_list([Arc::clone(&exception3)], Some(envelope()));
    let handler_exception = HandlerFailedException::from_list(
        envelope(),
        [
            Arc::clone(&exception1),
            Arc::clone(&exception2),
            delayed.into_throwable(),
        ],
    );
    assert!(same_exceptions(
        &[
            (int(0), &exception1),
            (int(1), &exception2),
            (int(2), &exception3)
        ],
        &handler_exception.get_wrapped_exceptions(None, true)
    ));
}

#[test]
fn testThatWrappedExceptionsRecursiveStringKeys() {
    let exception1 = thrown("LogicException", "");
    let exception2 = TestException::my_own("second");
    let exception3 = TestException::my_own("third");
    let delayed = DelayedMessageHandlingException::new(
        vec![(string("third"), Arc::clone(&exception3))],
        Some(envelope()),
    );
    let handler_exception = HandlerFailedException::new(
        envelope(),
        vec![
            (string("first"), Arc::clone(&exception1)),
            (string("second"), Arc::clone(&exception2)),
            (int(0), delayed.into_throwable()),
        ],
    );
    assert!(same_exceptions(
        &[
            (string("first"), &exception1),
            (string("second"), &exception2),
            (string("third"), &exception3)
        ],
        &handler_exception.get_wrapped_exceptions(None, true)
    ));
}

#[test]
fn testThatWrappedExceptionsByClassRecursive() {
    let exception1 = thrown("LogicException", "");
    let exception2 = TestException::my_own("second");
    let exception3 = TestException::my_own("third");
    let delayed =
        DelayedMessageHandlingException::from_list([Arc::clone(&exception3)], Some(envelope()));
    let handler_exception = HandlerFailedException::from_list(
        envelope(),
        [
            exception1,
            Arc::clone(&exception2),
            delayed.into_throwable(),
        ],
    );
    assert!(same_exceptions(
        &[(int(0), &exception2), (int(1), &exception3)],
        &handler_exception.get_wrapped_exceptions(Some(MY_OWN_EXCEPTION), true)
    ));
}
