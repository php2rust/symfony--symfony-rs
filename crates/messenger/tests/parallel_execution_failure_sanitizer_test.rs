//! Upstream: symfony/messenger Tests/Execution/ParallelExecutionFailureSanitizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{
    HandlerFailedException, WrappedExceptions, downcast, thrown,
};
use php2rs_rustfony_messenger::execution::parallel_execution_failure_sanitizer::sanitize_error;

use crate::support::dummy_message;

#[test]
fn testSerializableErrorsAreKept() {
    let envelope = Envelope::new(dummy_message("Hello"), Vec::new());
    let exception = thrown("RuntimeException", "boom");
    let error = sanitize_error(
        &HandlerFailedException::new(
            envelope.clone(),
            vec![(Key::from("handler"), Arc::clone(&exception))],
        )
        .into_throwable(),
        &envelope,
    );
    let wrapped = downcast::<HandlerFailedException>(&error)
        .unwrap()
        .get_wrapped_exceptions(None, false);
    assert_eq!(1, wrapped.len());
    assert_eq!(Key::from("handler"), wrapped[0].0);
    assert!(Arc::ptr_eq(&exception, &wrapped[0].1));
}
