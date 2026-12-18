//! `TransportInterface`.
//!
//! Upstream: symfony/webhook Server/TransportInterface.php

use symfony_remote_event::RemoteEvent;

use crate::exception::Result;
use crate::subscriber::Subscriber;

/// `TransportInterface`.
pub trait TransportInterface: Send + Sync {
    /// `send($subscriber, $event)`.
    ///
    /// # Errors
    ///
    /// What the configurators and the HTTP client throw.
    fn send(&self, subscriber: &Subscriber, event: &RemoteEvent) -> Result<()>;
}
