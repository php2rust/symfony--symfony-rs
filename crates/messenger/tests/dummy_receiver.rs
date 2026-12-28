//! The receivers of the worker tests: `DummyReceiver` and its subclasses.
//!
//! Upstream: symfony/messenger Tests/Fixtures/DummyReceiver.php Tests/Fixtures/ResettableDummyReceiver.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use php2rs_rustfony_messenger::transport::CloseableTransportInterface;
use php2rs_rustfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, QueueReceiverInterface, Receiver, ReceiverInterface,
};

/// What `keepalive()` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keepalive {
    /// `DummyKeepaliveReceiver`: records the envelope.
    Record,
    /// `ThrowingKeepaliveReceiver`: "Connection to the broker was lost.".
    Throw,
}

/// `null`, a list of envelopes, or a `\Throwable` that `get()` throws.
type Delivery = std::result::Result<Option<Vec<Envelope>>, Throwable>;

type Hook = Box<dyn Fn() + Send + Sync>;

/// `DummyReceiver`, with the behavior of its subclasses switched on by
/// the `with_*` builders.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per `DummyReceiver` subclass"
)]
pub struct DummyReceiver {
    deliveries: Mutex<VecDeque<Delivery>>,
    acknowledged: Mutex<Vec<Envelope>>,
    rejected: Mutex<Vec<Envelope>>,
    fetch_sizes: Mutex<Vec<i64>>,
    queue: bool,
    pub queue_names: Mutex<Vec<Vec<String>>>,
    pub get_from_queues_fetch_sizes: Mutex<Vec<i64>>,
    keepalive: Option<Keepalive>,
    connection_keepalive: bool,
    pub keepalive_envelopes: Mutex<Vec<Envelope>>,
    closeable: bool,
    close_exception: Option<Throwable>,
    pub close_count: AtomicUsize,
    resettable: bool,
    has_been_reset: AtomicBool,
    throwing_ack: bool,
    /// Runs at the end of `get()` (`raiseAlarmOnGet`).
    on_get: Mutex<Option<Hook>>,
}

impl DummyReceiver {
    /// `new DummyReceiver($deliveriesOfEnvelopes)`; `None` is a `null`
    /// delivery.
    pub fn new(deliveries: Vec<Option<Vec<Envelope>>>) -> Self {
        Self {
            deliveries: Mutex::new(deliveries.into_iter().map(Ok).collect()),
            ..Self::default()
        }
    }

    /// The same, where a delivery can also be a failure to fetch.
    pub fn failing(deliveries: Vec<std::result::Result<Vec<Envelope>, Throwable>>) -> Self {
        Self {
            deliveries: Mutex::new(deliveries.into_iter().map(|d| d.map(Some)).collect()),
            ..Self::default()
        }
    }

    /// `ConnectionKeepaliveReceiverInterface` on a `DummyKeepaliveReceiver`.
    pub fn with_connection_keepalive(mut self) -> Self {
        self.connection_keepalive = true;
        self.with_keepalive(Keepalive::Record)
    }

    /// `new DummyReceiver([[...], [...]])`.
    pub fn of(deliveries: Vec<Vec<Envelope>>) -> Self {
        Self::new(deliveries.into_iter().map(Some).collect())
    }

    /// `DummyQueueReceiver`.
    pub fn with_queues(mut self) -> Self {
        self.queue = true;
        self
    }

    /// `DummyKeepaliveReceiver` or `ThrowingKeepaliveReceiver`.
    pub fn with_keepalive(mut self, keepalive: Keepalive) -> Self {
        self.keepalive = Some(keepalive);
        self
    }

    /// `DummyCloseableReceiver($deliveries, $closeException)`.
    pub fn closeable(mut self, close_exception: Option<Throwable>) -> Self {
        self.closeable = true;
        self.close_exception = close_exception;
        self
    }

    /// `ResettableDummyReceiver`.
    pub fn resettable(mut self) -> Self {
        self.resettable = true;
        self
    }

    /// `ThrowingAckReceiver`.
    pub fn throwing_ack(mut self) -> Self {
        self.throwing_ack = true;
        self
    }

    /// Runs `hook` at the end of each `get()`.
    pub fn on_get(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self.on_get.lock().unwrap() = Some(Box::new(hook));
    }

    pub fn shared(self) -> Arc<Self> {
        Arc::new(self)
    }

    pub fn get_acknowledge_count(&self) -> usize {
        self.acknowledged.lock().unwrap().len()
    }

    pub fn get_reject_count(&self) -> usize {
        self.rejected.lock().unwrap().len()
    }

    pub fn get_acknowledged_envelopes(&self) -> Vec<Envelope> {
        self.acknowledged.lock().unwrap().clone()
    }

    pub fn get_rejected_envelopes(&self) -> Vec<Envelope> {
        self.rejected.lock().unwrap().clone()
    }

    pub fn get_fetch_sizes(&self) -> Vec<i64> {
        self.fetch_sizes.lock().unwrap().clone()
    }

    pub fn close_count(&self) -> usize {
        self.close_count.load(Ordering::SeqCst)
    }

    /// `ResettableDummyReceiver::reset()`.
    pub fn reset(&self) {
        assert!(self.resettable);
        self.has_been_reset.store(true, Ordering::SeqCst);
    }

    pub fn has_been_reset(&self) -> bool {
        self.has_been_reset.load(Ordering::SeqCst)
    }
}

/// The receiver as the worker takes it.
pub fn receiver(receiver: &Arc<DummyReceiver>) -> Receiver {
    Arc::clone(receiver) as Receiver
}

impl ReceiverInterface for DummyReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.fetch_sizes
            .lock()
            .unwrap()
            .push(fetch_size.unwrap_or(1));

        let delivery = self
            .deliveries
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(None))?;

        if let Some(hook) = self.on_get.lock().unwrap().as_ref() {
            hook();
        }

        Ok(delivery.unwrap_or_default())
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.acknowledged.lock().unwrap().push(envelope.clone());

        if self.throwing_ack {
            return Err(MessengerException::new(
                ExceptionClass::Transport,
                "Could not acknowledge the message.",
            )
            .into());
        }
        Ok(())
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.rejected.lock().unwrap().push(envelope.clone());
        Ok(())
    }

    fn as_queue_receiver(&self) -> Option<&dyn QueueReceiverInterface> {
        self.queue.then_some(self as &dyn QueueReceiverInterface)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        self.keepalive
            .is_some()
            .then_some(self as &dyn KeepaliveReceiverInterface)
    }

    fn is_connection_keepalive_receiver(&self) -> bool {
        self.connection_keepalive
    }

    fn as_closeable(&self) -> Option<&dyn CloseableTransportInterface> {
        self.closeable
            .then_some(self as &dyn CloseableTransportInterface)
    }
}

impl QueueReceiverInterface for DummyReceiver {
    fn get_from_queues(
        &self,
        queue_names: &[String],
        fetch_size: Option<i64>,
    ) -> Result<Vec<Envelope>> {
        self.queue_names.lock().unwrap().push(queue_names.to_vec());
        self.get_from_queues_fetch_sizes
            .lock()
            .unwrap()
            .push(fetch_size.unwrap_or(1));

        self.get(fetch_size)
    }
}

impl KeepaliveReceiverInterface for DummyReceiver {
    fn keepalive(&self, envelope: &Envelope, _seconds: Option<i64>) -> Result<()> {
        if self.keepalive == Some(Keepalive::Throw) {
            return Err(MessengerException::new(
                ExceptionClass::Transport,
                "Connection to the broker was lost.",
            )
            .into());
        }
        self.keepalive_envelopes
            .lock()
            .unwrap()
            .push(envelope.clone());
        Ok(())
    }
}

impl CloseableTransportInterface for DummyReceiver {
    fn close(&self) -> Result<()> {
        self.close_count.fetch_add(1, Ordering::SeqCst);

        match &self.close_exception {
            Some(e) => Err(Arc::clone(e)),
            None => Ok(()),
        }
    }
}

/// `createStub(ReceiverInterface::class)` whose `get()` throws.
pub struct FailingReceiver(pub Throwable);

impl ReceiverInterface for FailingReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Err(Arc::clone(&self.0))
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

impl std::fmt::Debug for DummyReceiver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DummyReceiver").finish_non_exhaustive()
    }
}

/// The receiver as a service object: a `ResettableDummyReceiver` has
/// `reset()`.
impl php2rs_compatibility_tools::value::value::PhpObject for DummyReceiver {
    fn class(&self) -> &str {
        if self.resettable {
            "Symfony\\Component\\Messenger\\Tests\\Fixtures\\ResettableDummyReceiver"
        } else {
            "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyReceiver"
        }
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        if self.resettable {
            vec!["reset".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[php2rs_compatibility_tools::value::Value],
    ) -> Option<
        std::result::Result<
            php2rs_compatibility_tools::value::Value,
            php2rs_compatibility_tools::value::Thrown,
        >,
    > {
        (self.resettable && name == "reset").then(|| {
            self.reset();
            Ok(php2rs_compatibility_tools::value::Value::Null)
        })
    }
}
