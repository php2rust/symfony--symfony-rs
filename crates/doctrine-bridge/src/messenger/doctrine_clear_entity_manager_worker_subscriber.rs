//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineClearEntityManagerWorkerSubscriber:
//! clears the object managers after each message the worker handled or
//! failed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineClearEntityManagerWorkerSubscriber.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_persistence::ManagerRegistry;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_messenger::event::{WorkerMessageFailedEvent, WorkerMessageHandledEvent};
use symfony_messenger::exception::ThrowableError;

/// `DoctrineClearEntityManagerWorkerSubscriber`.
pub struct DoctrineClearEntityManagerWorkerSubscriber {
    manager_registry: Arc<dyn ManagerRegistry>,
}

impl fmt::Debug for DoctrineClearEntityManagerWorkerSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineClearEntityManagerWorkerSubscriber")
            .finish_non_exhaustive()
    }
}

impl DoctrineClearEntityManagerWorkerSubscriber {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineClearEntityManagerWorkerSubscriber";

    /// `new DoctrineClearEntityManagerWorkerSubscriber($managerRegistry)`.
    #[must_use]
    pub fn new(manager_registry: Arc<dyn ManagerRegistry>) -> Self {
        Self { manager_registry }
    }

    /// `onWorkerMessageHandled()`.
    ///
    /// # Errors
    ///
    /// What a manager's `clear()` throws.
    pub fn on_worker_message_handled(&self) -> Result<(), Thrown> {
        self.clear_entity_managers()
    }

    /// `onWorkerMessageFailed()`.
    ///
    /// # Errors
    ///
    /// What a manager's `clear()` throws.
    pub fn on_worker_message_failed(&self) -> Result<(), Thrown> {
        self.clear_entity_managers()
    }

    /// `clearEntityManagers()`.
    fn clear_entity_managers(&self) -> Result<(), Thrown> {
        for (_name, manager) in self.manager_registry.get_managers()? {
            manager.clear()?;
        }
        Ok(())
    }
}

impl Callable for DoctrineClearEntityManagerWorkerSubscriber {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "onWorkerMessageHandled" => self.on_worker_message_handled(),
            "onWorkerMessageFailed" => self.on_worker_message_failed(),
            other => return Err(UndefinedMethod::error(Self::CLASS, other)),
        };
        result.map_err(|e| {
            Box::new(ThrowableError(Arc::new(e))) as symfony_event_dispatcher::Throwable
        })
    }
}

impl EventSubscriber for DoctrineClearEntityManagerWorkerSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            (
                WorkerMessageHandledEvent::CLASS,
                Subscription::Method("onWorkerMessageHandled"),
            ),
            (
                WorkerMessageFailedEvent::CLASS,
                Subscription::Method("onWorkerMessageFailed"),
            ),
        ]
    }
}
