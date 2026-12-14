//! Port of symfony/notifier Chatter.php, Texter.php, ChatterInterface.php
//! and TexterInterface.php: one type with a [`Kind`] (they differ only in
//! their name).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Chatter.php Texter.php ChatterInterface.php TexterInterface.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::bus::SharedBus;
use crate::event::MessageEvent;
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::transport::{SharedTransport, TransportInterface};
use crate::{Error, Result};

/// Which class it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `Chatter` (`chat`).
    Chatter,
    /// `Texter` (`texter`).
    Texter,
}

/// `final class Chatter implements ChatterInterface` and `final class
/// Texter implements TexterInterface`.
pub struct Chatter {
    kind: Kind,
    transport: SharedTransport,
    bus: Option<SharedBus>,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

/// `Texter`.
pub type Texter = Chatter;

impl std::fmt::Debug for Chatter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chatter")
            .field("kind", &self.kind)
            .field("transport", &self.transport.to_string())
            .field("bus", &self.bus.is_some())
            .finish_non_exhaustive()
    }
}

impl Chatter {
    /// `Chatter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Chatter";
    /// `Texter::class`.
    pub const TEXTER_CLASS: &'static str = "Symfony\\Component\\Notifier\\Texter";

    /// `new Chatter($transport, $bus, $dispatcher)`.
    pub fn new(
        transport: SharedTransport,
        bus: Option<SharedBus>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        Self {
            kind: Kind::Chatter,
            transport,
            bus,
            dispatcher,
        }
    }

    /// `new Texter($transport, $bus, $dispatcher)`.
    pub fn texter(
        transport: SharedTransport,
        bus: Option<SharedBus>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        Self {
            kind: Kind::Texter,
            ..Self::new(transport, bus, dispatcher)
        }
    }

    /// The class.
    pub fn kind(&self) -> Kind {
        self.kind
    }
}

impl TransportInterface for Chatter {
    fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
        let Some(bus) = &self.bus else {
            return self.transport.send(message);
        };
        if let Some(dispatcher) = &self.dispatcher {
            dispatcher
                .dispatch(&mut MessageEvent::new(message.clone(), true), None)
                .map_err(Error::from_throwable)?;
        }
        bus.dispatch(message)?;
        Ok(None)
    }

    fn supports(&self, message: &dyn MessageInterface) -> bool {
        self.transport.supports(message)
    }

    fn to_string(&self) -> String {
        match self.kind {
            Kind::Chatter => "chat",
            Kind::Texter => "texter",
        }
        .to_owned()
    }
}
