//! Upstream: symfony/messenger Tests/Command/StopWorkersCommandTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php_value::{PhpArray, Value};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_messenger::command::StopWorkersCommand;

use crate::stop_worker_on_restart_signal_listener_test::{Calls, MockPool};

fn pool(saved: bool, calls: &Arc<Calls>) -> Arc<MockPool> {
    Arc::new(MockPool {
        hit: false,
        value: Value::Null,
        saved,
        calls: Arc::clone(calls),
    })
}

#[test]
fn testItSetsCacheItem() {
    let calls = Arc::new(Calls::default());
    let command = StopWorkersCommand::command(pool(true, &calls)).unwrap();

    let mut tester = CommandTester::new(command);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, calls.set.load(Ordering::SeqCst));
    assert_eq!(1, calls.get_item.load(Ordering::SeqCst));
    assert_eq!(1, calls.save.load(Ordering::SeqCst));
}

#[test]
fn testSuccessMessageGoesToStdout() {
    let calls = Arc::new(Calls::default());
    let command = StopWorkersCommand::command(pool(true, &calls)).unwrap();

    let mut tester = CommandTester::new(command);
    tester.set_capture_stderr_separately(true);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(stdout.contains("Signal successfully sent"), "{stdout}");
    assert!(!stderr.contains("Signal successfully sent"), "{stderr}");
}

#[test]
fn testItFailsWhenTheSignalCannotBeSaved() {
    let calls = Arc::new(Calls::default());
    let mut tester = CommandTester::new(StopWorkersCommand::command(pool(false, &calls)).unwrap());
    tester.set_capture_stderr_separately(true);

    assert_eq!(
        1,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );
    let stderr = tester.get_error_output(false).unwrap();
    assert!(stderr.contains("Failed to send the signal"), "{stderr}");
    assert_eq!("", tester.get_display(false).unwrap());
}
