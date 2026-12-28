//! Upstream: symfony/messenger Tests/WorkerRestarterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_messenger::WorkerRestarter;
use php2rs_rustfony_messenger::exception::ExceptionClass;

use crate::stop_worker_on_restart_signal_listener_test::MockPool;

/// `restart(...$transportNames)`: the keys of the saved items.
fn restart(transport_names: &[&str]) -> Vec<String> {
    let pool = Arc::new(MockPool::default());
    WorkerRestarter::new(Arc::clone(&pool) as _)
        .invoke(&names(transport_names))
        .unwrap();
    for (key, value) in &*pool.saved.lock().unwrap() {
        assert!(matches!(value, Value::Float(_)), "{key}");
    }
    pool.saved_keys()
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

#[test]
fn testRestartAllWorkers() {
    assert_eq!(["workers.restart_requested_timestamp"], *restart(&[]));
}

#[test]
fn testRestartTheWorkersOfSomeTransports() {
    assert_eq!(
        [
            "workers.restart_requested_timestamp.scheduler_default",
            "workers.restart_requested_timestamp.app%3Aemails",
        ],
        *restart(&["scheduler_default", "app:emails"])
    );
}

#[test]
fn testItSignalsEveryTransportBeforeFailing() {
    let pool = Arc::new(MockPool {
        refused: Some("workers.restart_requested_timestamp.failing"),
        ..MockPool::default()
    });

    let error = WorkerRestarter::new(Arc::clone(&pool) as _)
        .invoke(&names(&["failing", "async"]))
        .expect_err("A failed save must throw.");

    assert_eq!(ExceptionClass::Runtime.fqcn(), error.class());
    assert_eq!(
        [
            "workers.restart_requested_timestamp.failing",
            "workers.restart_requested_timestamp.async",
        ],
        *pool.saved_keys()
    );
}
