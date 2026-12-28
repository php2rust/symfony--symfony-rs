//! Port of Symfony\Bundle\FrameworkBundle\Test\MessengerAssertionsTrait.php:
//! the assertions and helpers of a `KernelTestCase` for the messages queued
//! on in-memory Messenger transports.
//!
//! The kernel empties in-memory transports before each request of the test
//! client. These helpers still see the messages queued during the previous
//! requests, until the kernel is shut down at the end of the test.
//!
//! Rust cannot autoload a class by its name: the message class of
//! `assertQueuedMessageCount()` exists when it is in the class table, or when
//! a queued message is an instance of it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/MessengerAssertionsTrait.php

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::service_object::call_method;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_event_dispatcher::{EventDispatcherInterface, Listener, ScopedEventDispatcher};
use symfony_messenger::dependency_injection::services::{
    bus_of, in_memory_transport, transport_of,
};
use symfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerRunningEvent,
};
use symfony_messenger::event_listener::{
    StopWorkerOnIdleListener, StopWorkerOnMessageLimitListener,
};
use symfony_messenger::exception::{Throwable, ThrowableError};
use symfony_messenger::stamp::{
    RedeliveryStamp, SentToFailureTransportStamp, Stamp, TransportMessageIdStamp,
};
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::receiver::{
    ListableReceiverInterface as _, Receiver, ReceiverInterface,
};
use symfony_messenger::worker::{RunOptions, Worker, WorkerOptions};
use symfony_messenger::{Envelope, exception};
use symfony_type_info::class_table;

use super::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use super::phpunit::{AssertionError, assert_count, fail};

/// The messages `consumeQueuedMessages()` handles without a limit before it
/// fails.
const MAXIMUM: i64 = 1000;

fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> AssertionError {
    AssertionError::Thrown(Box::new(error))
}

fn throwable(error: Throwable) -> AssertionError {
    AssertionError::Thrown(Box::new(ThrowableError(error)))
}

/// Reads the messages sent for retry without waiting for their delay, so
/// that a test does not have to.
struct RetryAwareReceiver {
    /// The live transport comes last.
    transports: Vec<Arc<InMemoryTransport>>,
    /// Leaves the messages sent to a failure transport where they are.
    skip_failed_messages: bool,
    /// `$origins`: the transport each message comes from, by the instance of
    /// its `TransportMessageIdStamp`.
    origins: Mutex<Vec<(Stamp, usize)>>,
}

impl RetryAwareReceiver {
    fn new(transports: Vec<Arc<InMemoryTransport>>, skip_failed_messages: bool) -> Self {
        Self {
            transports,
            skip_failed_messages,
            origins: Mutex::default(),
        }
    }

    fn is_skipped(&self, envelope: &Envelope) -> bool {
        self.skip_failed_messages && envelope.last(SentToFailureTransportStamp::CLASS).is_some()
    }

    fn track(&self, transport: usize, envelopes: &[Envelope]) {
        let mut origins = self.origins.lock().unwrap_or_else(PoisonError::into_inner);
        for envelope in envelopes {
            // ids restart at 1 when the kernel reboots, so the instance of the stamp tells where an envelope comes from
            if let Some(stamp) = envelope.last(TransportMessageIdStamp::CLASS) {
                origins.push((stamp, transport));
            }
        }
    }

    /// `getOrigin($envelope)`: `None` without a transport.
    fn origin(&self, envelope: &Envelope) -> Option<&Arc<InMemoryTransport>> {
        let origin = envelope
            .last(TransportMessageIdStamp::CLASS)
            .and_then(|stamp| {
                self.origins
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .iter()
                    .find(|(known, _)| Arc::ptr_eq(known, &stamp))
                    .map(|&(_, transport)| transport)
            });
        origin.map_or_else(
            || self.transports.last(),
            |transport| self.transports.get(transport),
        )
    }
}

impl ReceiverInterface for RetryAwareReceiver {
    fn get(&self, fetch_size: Option<i64>) -> exception::Result<Vec<Envelope>> {
        let fetch_size = usize::try_from(fetch_size.unwrap_or(1).max(1)).unwrap_or(usize::MAX);

        for (index, transport) in self.transports.iter().enumerate() {
            let envelopes: Vec<Envelope> = transport
                .get(Some(i64::MAX))?
                .into_iter()
                .filter(|envelope| !self.is_skipped(envelope))
                .take(fetch_size)
                .collect();
            if !envelopes.is_empty() {
                self.track(index, &envelopes);
                return Ok(envelopes);
            }
        }

        for (index, transport) in self.transports.iter().enumerate() {
            let envelopes: Vec<Envelope> = transport
                .all(None)?
                .into_iter()
                .filter(|envelope| {
                    envelope.last(RedeliveryStamp::CLASS).is_some() && !self.is_skipped(envelope)
                })
                .take(fetch_size)
                .collect();
            if !envelopes.is_empty() {
                self.track(index, &envelopes);
                return Ok(envelopes);
            }
        }

        Ok(Vec::new())
    }

    fn ack(&self, envelope: &Envelope) -> exception::Result<()> {
        self.origin(envelope)
            .map_or(Ok(()), |transport| transport.ack(envelope))
    }

    fn reject(&self, envelope: &Envelope) -> exception::Result<()> {
        self.origin(envelope)
            .map_or(Ok(()), |transport| transport.reject(envelope))
    }
}

/// The in-memory transport a service is, if it is one.
fn in_memory_of(service: Option<&Value>) -> Option<Arc<InMemoryTransport>> {
    in_memory_transport(&transport_of(service?)?)
}

/// The listeners `consumeQueuedMessages()` adds, and what they saw.
#[derive(Clone, Default)]
struct Observed {
    handled: Arc<AtomicU64>,
    processed: Arc<AtomicI64>,
    failures: Arc<Mutex<Vec<Throwable>>>,
}

impl Observed {
    /// Adds the listeners to `dispatcher`; the worker stops after `MAXIMUM`
    /// messages, or after `limit` ones.
    fn listen(
        &self,
        dispatcher: &impl EventDispatcherInterface,
        limit: Option<i64>,
    ) -> Result<(), AssertionError> {
        if limit.is_none() {
            let processed = Arc::clone(&self.processed);
            dispatcher
                .add_listener(
                    WorkerRunningEvent::CLASS,
                    Listener::closure(move |event, _, _| {
                        if let Some(event) = event.downcast_mut::<WorkerRunningEvent>()
                            && !event.is_worker_idle()
                            && MAXIMUM < processed.fetch_add(1, Ordering::SeqCst) + 1
                        {
                            event.get_worker().stop();
                        }
                        Ok(())
                    }),
                    0,
                )
                .map_err(thrown)?;
        }

        dispatcher
            .add_subscriber(Arc::new(StopWorkerOnIdleListener::new(None)))
            .map_err(thrown)?;
        if let Some(limit) = limit {
            let listener = StopWorkerOnMessageLimitListener::new(limit, None).map_err(throwable)?;
            dispatcher
                .add_subscriber(Arc::new(listener))
                .map_err(thrown)?;
        }

        let handled = Arc::clone(&self.handled);
        dispatcher
            .add_listener(
                WorkerMessageHandledEvent::CLASS,
                Listener::closure(move |_, _, _| {
                    handled.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                }),
                0,
            )
            .map_err(thrown)?;
        let failures = Arc::clone(&self.failures);
        dispatcher
            .add_listener(
                WorkerMessageFailedEvent::CLASS,
                Listener::closure(move |event, _, _| {
                    // a failure the retry strategy replays is not the outcome of this run
                    if let Some(event) = event.downcast_mut::<WorkerMessageFailedEvent>()
                        && !event.will_retry()
                    {
                        failures
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(Arc::clone(event.get_throwable()));
                    }
                    Ok(())
                }),
                0,
            )
            .map_err(thrown)
    }
}

impl<H: KernelTestCaseHooks> KernelTestCase<H> {
    /// `assertQueuedMessageCount($count, $transport, $messageClass,
    /// $message)`: the number of messages queued on an in-memory transport,
    /// or of those that are instances of `message_class`.
    ///
    /// # Errors
    ///
    /// The count differs; the transport is not an in-memory one; an
    /// `InvalidArgumentException` for a class that does not exist.
    pub fn assert_queued_message_count(
        &self,
        count: usize,
        transport: &str,
        message_class: Option<&str>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let mut envelopes = self.get_queued_messages(transport)?;

        if let Some(class) = message_class {
            envelopes.retain(|envelope| {
                let message = envelope.get_message();
                message.class().eq_ignore_ascii_case(class) || message.instance_of(class)
            });

            if envelopes.is_empty()
                && !class_table::class_exists(class)
                && !class_table::interface_exists(class)
            {
                return Err(thrown(crate::php_error_of(
                    "InvalidArgumentException",
                    format!(
                        "The message class \"{class}\" given to assertQueuedMessageCount() does not exist."
                    ),
                )));
            }
        }

        let default = format!(
            "Failed asserting that the \"{transport}\" transport has {count} queued message(s){}.",
            message_class.map_or_else(String::new, |class| format!(" of class \"{class}\""))
        );
        assert_count(
            count,
            envelopes.len(),
            if message.is_empty() {
                &default
            } else {
                message
            },
        )
    }

    /// `getQueuedMessages($transport)`: the envelopes queued on an in-memory
    /// transport, delayed ones included.
    ///
    /// # Errors
    ///
    /// The transport is not an in-memory one, or its serializer throws.
    pub fn get_queued_messages(&self, transport: &str) -> Result<Vec<Envelope>, AssertionError> {
        let mut envelopes = Vec::new();
        for transport in self.get_in_memory_transports(transport)? {
            envelopes.extend(transport.all(None).map_err(throwable)?);
        }
        Ok(envelopes)
    }

    /// `consumeQueuedMessages($transport, $limit)`: handles the messages
    /// queued on in-memory transports with the message bus of the
    /// application, and gives the number of messages that were handled.
    ///
    /// Without a transport name, all the in-memory transports are consumed
    /// together, by order of priority, until none of them has a message
    /// left. The messages that handlers dispatch along the way are handled
    /// too. The messages sent to a failure transport are left there. Without
    /// a limit, the call fails when the transports are not empty after 1000
    /// messages, as a handler might be dispatching messages endlessly.
    ///
    /// The worker listeners of the application run as in production. A
    /// failing message is sent for retry or to the failure transport, as
    /// configured. A message sent for retry is consumed again without waiting
    /// for its delay, so that the retries of a test play out within the call.
    /// A message the application delayed itself is left in the transport
    /// until it is due.
    ///
    /// # Errors
    ///
    /// The failure that exhausts the retries; the transports are not empty
    /// after 1000 messages; a transport is not an in-memory one.
    pub fn consume_queued_messages(
        &self,
        transport: Option<&str>,
        limit: Option<i64>,
    ) -> Result<u64, AssertionError> {
        let names = match transport {
            Some(transport) => vec![transport.to_owned()],
            None => self.get_in_memory_messenger_transports()?,
        };
        let mut receivers: Vec<(String, Receiver)> = Vec::new();
        for name in names {
            let transports = self.get_in_memory_transports(&name)?;
            let receiver = RetryAwareReceiver::new(transports, transport.is_none());
            receivers.push((name, Arc::new(receiver)));
        }

        let (bus, dispatcher) = self
            .with_test_container(|container| {
                Ok((
                    container.get("messenger.routable_message_bus", InvalidBehavior::Exception)?,
                    container.get("event_dispatcher", InvalidBehavior::Exception)?,
                ))
            })
            .map_err(thrown)?;
        let bus = bus.as_ref().and_then(bus_of);
        let dispatcher = dispatcher.as_ref().and_then(full_dispatcher_of);
        let (Some(bus), Some(dispatcher)) = (bus, dispatcher) else {
            return Err(thrown(crate::php_error(
                "The \"messenger.routable_message_bus\" and \"event_dispatcher\" services must be a message bus and an event dispatcher.",
            )));
        };
        let dispatcher = ScopedEventDispatcher::new(dispatcher);
        let observed = Observed::default();
        observed.listen(&dispatcher, limit)?;

        Worker::new(
            receivers,
            bus,
            WorkerOptions {
                event_dispatcher: Some(Arc::new(dispatcher)),
                ..WorkerOptions::default()
            },
        )
        .run(&RunOptions {
            sleep: 0,
            ..RunOptions::default()
        })
        .map_err(throwable)?;

        if MAXIMUM < observed.processed.load(Ordering::SeqCst) {
            let transports = transport.map_or_else(
                || "The in-memory Messenger transports are".to_owned(),
                |transport| format!("The \"{transport}\" Messenger transport is"),
            );
            return fail(format!(
                "{transports} not empty after 1000 messages. A handler might be dispatching messages endlessly. Pass a limit to consumeQueuedMessages() to consume more messages."
            ));
        }

        let failure = observed
            .failures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first()
            .cloned();
        match failure {
            Some(failure) => Err(throwable(failure)),
            None => Ok(observed.handled.load(Ordering::SeqCst)),
        }
    }

    /// `getMessengerTransport($transport)`: the in-memory transport
    /// registered under the given name.
    ///
    /// # Errors
    ///
    /// The transport is not registered, or is not an in-memory one.
    pub fn get_messenger_transport(
        &self,
        transport: &str,
    ) -> Result<Arc<InMemoryTransport>, AssertionError> {
        let id = format!("messenger.transport.{transport}");
        let service = self
            .with_test_container(|container| {
                if !container.has(&id)? {
                    return Ok(None);
                }
                container.get(&id, InvalidBehavior::Exception).map(Some)
            })
            .map_err(thrown)?;

        let Some(service) = service else {
            return fail(format!(
                "The \"{transport}\" Messenger transport is not registered. Did you forget to configure it under \"framework.messenger.transports\"?"
            ));
        };
        in_memory_of(service.as_ref()).map_or_else(
            || {
                fail(format!(
                    "The \"{transport}\" Messenger transport is not an in-memory transport. Configure \"in-memory://\" as its DSN in the test environment to make queued message assertions."
                ))
            },
            Ok,
        )
    }

    /// `array_keys(getInMemoryMessengerTransports())`: the names of the
    /// in-memory transports of the application, in the order of their
    /// priority.
    fn get_in_memory_messenger_transports(&self) -> Result<Vec<String>, AssertionError> {
        let transports = self
            .with_test_container(|container| {
                if !container.has("messenger.receiver_locator")? {
                    return Ok(None);
                }

                let receivers = container
                    .get("messenger.receiver_locator", InvalidBehavior::Exception)?
                    .unwrap_or_default();
                let provided = call_method(&receivers, "getProvidedServices", &[])?;
                let mut transports = Vec::new();

                // the locator also lists each receiver under its service id, while getMessengerTransport() accepts only transport names
                for (name, _) in provided.as_array().into_iter().flatten() {
                    let name = String::from_utf8_lossy(&name.bytes()).into_owned();
                    if container.has(&format!("messenger.transport.{name}"))? {
                        let receiver =
                            call_method(&receivers, "get", &[Value::from(name.as_str())])?;
                        if in_memory_of(Some(&receiver)).is_some() {
                            transports.push(name);
                        }
                    }
                }

                Ok(Some(transports))
            })
            .map_err(thrown)?;

        transports.map_or_else(
            || {
                fail(
                    "Cannot list the Messenger transports. Is Messenger enabled, and is the \"symfony/console\" package installed?",
                )
            },
            Ok,
        )
    }

    /// `getInMemoryTransports($transport)`: the copies of an in-memory
    /// transport kept when the client reset the kernel, then the transport
    /// itself.
    fn get_in_memory_transports(
        &self,
        transport: &str,
    ) -> Result<Vec<Arc<InMemoryTransport>>, AssertionError> {
        let in_memory_transport = self.get_messenger_transport(transport)?;
        let kept = self
            .with_test_container(|container| {
                Ok(container.get_kept_state(&format!("messenger.transport.{transport}")))
            })
            .map_err(thrown)?;

        Ok(kept
            .iter()
            .filter_map(|kept| in_memory_of(Some(kept)))
            .chain([in_memory_transport])
            .collect())
    }
}
