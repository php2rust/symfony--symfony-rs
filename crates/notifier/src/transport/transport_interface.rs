//! Port of symfony/notifier Transport/TransportInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/TransportInterface.php

use std::any::Any;
use std::sync::Arc;

use crate::Result;
use crate::message::{MessageInterface, SentMessage, SharedMessage};

/// `TransportInterface` (a `Stringable`). `send()` gives `None` where
/// PHP's `ChatterInterface`/`TexterInterface` give `null` (the message
/// went to the bus).
pub trait TransportInterface: Any + Send + Sync {
    /// `send($message)`.
    ///
    /// # Errors
    ///
    /// What the transport throws.
    fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>>;

    /// `supports($message)`.
    fn supports(&self, message: &dyn MessageInterface) -> bool;

    /// `(string) $transport`.
    fn to_string(&self) -> String;
}

/// A shared transport.
pub type SharedTransport = Arc<dyn TransportInterface>;

/// `$a === $b` of two transports.
pub fn same(a: &SharedTransport, b: &SharedTransport) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}
