//! Port of Tests/EventListener/AuditTrailListenerTest.php.
//!
//! Upstream: symfony/workflow Tests/EventListener/AuditTrailListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_workflow::event_listener::AuditTrailListener;
use php2rs_rustfony_workflow::marking_store::MethodMarkingStore;
use php2rs_rustfony_workflow::{Workflow, WorkflowInterface as _};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};

use crate::fixtures::Subject;
use crate::workflow_builder::create_simple_workflow_definition;

/// The test's `Logger extends AbstractLogger`: keeps the messages.
#[derive(Default)]
struct Logger {
    logs: Mutex<Vec<String>>,
}

impl LoggerInterface for Logger {
    fn log(&self, _level: LogLevel, message: &str, _context: Context) {
        self.logs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message.to_owned());
    }
}

#[test]
fn testItWorks() {
    let definition = create_simple_workflow_definition();
    let object = Subject::new();
    let logger = Arc::new(Logger::default());

    let ed = Arc::new(EventDispatcher::new());
    ed.add_subscriber(Arc::new(AuditTrailListener::new(logger.clone())))
        .unwrap();

    let workflow = Workflow::new(
        Arc::new(definition),
        Some(Arc::new(MethodMarkingStore::default())),
        Some(ed),
        Workflow::UNNAMED,
        None,
    )
    .unwrap();
    workflow
        .apply(&object.object(), "t1", PhpArray::new())
        .unwrap();

    let expected = [
        "Leaving \"a\" for subject of class \"Symfony\\Component\\Workflow\\Tests\\Subject\" in workflow \"unnamed\".",
        "Transition \"t1\" for subject of class \"Symfony\\Component\\Workflow\\Tests\\Subject\" in workflow \"unnamed\".",
        "Entering \"b\" for subject of class \"Symfony\\Component\\Workflow\\Tests\\Subject\" in workflow \"unnamed\".",
    ];
    assert_eq!(*logger.logs.lock().unwrap(), expected);
}
