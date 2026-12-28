//! Port of symfony/notifier Transport/NullTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/NullTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::transport_interface::TransportInterface;
use crate::event::{MessageEvent, SentMessageEvent};
use crate::message::{MessageInterface, NullMessage, SentMessage, SharedMessage};
use crate::{Error, Result};

/// `class NullTransport implements TransportInterface`.
#[derive(Clone, Default)]
pub struct NullTransport {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl std::fmt::Debug for NullTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NullTransport")
            .field("dispatcher", &self.dispatcher.is_some())
            .finish()
    }
}

impl NullTransport {
    /// `NullTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Transport\\NullTransport";

    /// `new NullTransport($dispatcher)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self { dispatcher }
    }
}

impl TransportInterface for NullTransport {
    fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
        let message: SharedMessage = Arc::new(NullMessage::new(message.clone()));
        let sent = SentMessage::new(message.clone(), self.to_string(), PhpArray::new());
        let Some(dispatcher) = &self.dispatcher else {
            return Ok(Some(sent));
        };
        dispatcher
            .dispatch(&mut MessageEvent::new(message, false), None)
            .map_err(Error::from_throwable)?;
        dispatcher
            .dispatch(&mut SentMessageEvent::new(sent.clone()), None)
            .map_err(Error::from_throwable)?;
        Ok(Some(sent))
    }

    fn supports(&self, _message: &dyn MessageInterface) -> bool {
        true
    }

    fn to_string(&self) -> String {
        "null".to_owned()
    }
}
