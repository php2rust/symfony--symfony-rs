//! The events of the sync transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Event/SyncMessageFailedEvent.php Event/SyncMessageRetryingEvent.php

use symfony_event_dispatcher_contracts::EventObject;

use crate::Envelope;
use crate::exception::Throwable;

/// `SyncMessageFailedEvent` (final): handling a message through the sync
/// transport failed; before it is retried, sent to the failure transport
/// or rethrown.
#[derive(Clone)]
pub struct SyncMessageFailedEvent {
    envelope: Envelope,
    transport_name: String,
    throwable: Throwable,
    will_retry: bool,
}

impl SyncMessageFailedEvent {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Event\\SyncMessageFailedEvent";

    /// `new SyncMessageFailedEvent($envelope, $transportName, $throwable,
    /// $willRetry)`.
    pub fn new(
        envelope: Envelope,
        transport_name: impl Into<String>,
        throwable: Throwable,
        will_retry: bool,
    ) -> Self {
        Self {
            envelope,
            transport_name: transport_name.into(),
            throwable,
            will_retry,
        }
    }

    /// `getEnvelope()`.
    pub const fn get_envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// `getTransportName()`.
    pub fn get_transport_name(&self) -> &str {
        &self.transport_name
    }

    /// `getThrowable()`.
    pub const fn get_throwable(&self) -> &Throwable {
        &self.throwable
    }

    /// `willRetry()`.
    pub const fn will_retry(&self) -> bool {
        self.will_retry
    }
}

impl EventObject for SyncMessageFailedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

/// `SyncMessageRetryingEvent` (final): right before the sync transport
/// handles a failed message again.
#[derive(Clone)]
pub struct SyncMessageRetryingEvent {
    envelope: Envelope,
    transport_name: String,
}

impl SyncMessageRetryingEvent {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Event\\SyncMessageRetryingEvent";

    /// `new SyncMessageRetryingEvent($envelope, $transportName)`.
    pub fn new(envelope: Envelope, transport_name: impl Into<String>) -> Self {
        Self {
            envelope,
            transport_name: transport_name.into(),
        }
    }

    /// `getEnvelope()`.
    pub const fn get_envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// `getTransportName()`.
    pub fn get_transport_name(&self) -> &str {
        &self.transport_name
    }
}

impl EventObject for SyncMessageRetryingEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}
