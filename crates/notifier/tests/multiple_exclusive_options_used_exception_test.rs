//! Upstream: symfony/notifier Tests/Exception/MultipleExclusiveOptionsUsedExceptionTest.php

use php2rs_rustfony_notifier::Error;

#[test]
fn testMessage() {
    let exception = Error::multiple_exclusive_options_used(&["foo", "bar"], &["foo", "bar", "baz"]);

    assert_eq!(
        "Multiple exclusive options have been used \"foo\", \"bar\". Only one of \"foo\", \"bar\", \"baz\" can be used.",
        exception.message()
    );
}
