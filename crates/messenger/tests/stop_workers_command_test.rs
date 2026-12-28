//! Upstream: symfony/messenger Tests/Command/StopWorkersCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::command::StopWorkersCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::stop_worker_on_restart_signal_listener_test::MockPool;

const RESTART_REQUESTED: &str = "workers.restart_requested_timestamp";

fn command(pool: &Arc<MockPool>) -> CommandTester {
    CommandTester::new(StopWorkersCommand::command(Arc::clone(pool) as _).unwrap())
}

#[test]
fn testItSetsCacheItem() {
    let pool = Arc::new(MockPool::default());

    command(&pool)
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!([RESTART_REQUESTED], *pool.saved_keys());
}

#[test]
fn testItStopsTheWorkersOfTheGivenTransports() {
    let pool = Arc::new(MockPool::default());

    let mut tester = command(&pool);
    let mut input = PhpArray::new();
    let receivers = ["scheduler_default", "async"].map(Value::from);
    input.insert("receivers", Value::Array(PhpArray::list(receivers)));
    tester.execute(input, ExecuteOptions::default()).unwrap();

    assert_eq!(
        [
            "workers.restart_requested_timestamp.scheduler_default",
            "workers.restart_requested_timestamp.async",
        ],
        *pool.saved_keys()
    );
    let display = tester.get_display(false).unwrap();
    let display: Vec<&str> = display.split_whitespace().collect();
    assert!(display.join(" ").contains(
        "Signal successfully sent to stop the workers that consume \"scheduler_default\", \"async\"."
    ));
}

#[test]
fn testSuccessMessageGoesToStdout() {
    let mut tester = command(&Arc::new(MockPool::default()));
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
    let mut tester = command(&Arc::new(MockPool {
        refused: Some(RESTART_REQUESTED),
        ..MockPool::default()
    }));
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
