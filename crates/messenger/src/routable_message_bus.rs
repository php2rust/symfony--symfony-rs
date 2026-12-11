//! Port of Symfony\Component\Messenger\RoutableMessageBus.php: dispatches
//! an envelope on the bus its `BusNameStamp` names.
//!
//! PHP reads the buses from a PSR-11 container; here they come from a
//! [`BusLocator`], a container of buses by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger RoutableMessageBus.php

use std::fmt;
use std::sync::Arc;

use php_value::Object;

use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::message_bus::MessageBusInterface;
use crate::stamp::{BusNameStamp, Stamp};

/// The PSR-11 container of buses: `has($id)` and `get($id)`.
pub trait BusLocator: Send + Sync {
    fn has(&self, id: &str) -> bool;

    /// The bus `id`, when [`BusLocator::has`] is true.
    fn get(&self, id: &str) -> Option<Arc<dyn MessageBusInterface>>;
}

/// A [`BusLocator`] over a list of named buses.
#[derive(Clone, Default)]
pub struct BusMap(pub Vec<(String, Arc<dyn MessageBusInterface>)>);

impl BusLocator for BusMap {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|(name, _)| name == id)
    }

    fn get(&self, id: &str) -> Option<Arc<dyn MessageBusInterface>> {
        self.0
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, bus)| Arc::clone(bus))
    }
}

/// `RoutableMessageBus`.
pub struct RoutableMessageBus {
    bus_locator: Arc<dyn BusLocator>,
    fallback_bus: Option<Arc<dyn MessageBusInterface>>,
}

impl fmt::Debug for RoutableMessageBus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoutableMessageBus").finish_non_exhaustive()
    }
}

impl RoutableMessageBus {
    /// `new RoutableMessageBus($busLocator, $fallbackBus)`.
    pub fn new(
        bus_locator: Arc<dyn BusLocator>,
        fallback_bus: Option<Arc<dyn MessageBusInterface>>,
    ) -> Self {
        Self {
            bus_locator,
            fallback_bus,
        }
    }

    /// `getMessageBus($busName)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown bus.
    pub fn get_message_bus(&self, bus_name: &str) -> Result<Arc<dyn MessageBusInterface>> {
        match self
            .bus_locator
            .get(bus_name)
            .filter(|_| self.bus_locator.has(bus_name))
        {
            Some(bus) => Ok(bus),
            None => Err(MessengerException::new(
                ExceptionClass::InvalidArgument,
                format!("Bus named \"{bus_name}\" does not exist."),
            )
            .into()),
        }
    }
}

impl MessageBusInterface for RoutableMessageBus {
    fn dispatch(&self, envelope: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let Some(bus_name) = envelope.downcast_ref::<Envelope>().map(|envelope| {
            envelope
                .last_of::<BusNameStamp>(BusNameStamp::CLASS)
                .map(|stamp| stamp.get_bus_name().clone())
        }) else {
            return Err(MessengerException::new(
                ExceptionClass::InvalidArgument,
                "Messages passed to RoutableMessageBus::dispatch() must be inside an Envelope.",
            )
            .into());
        };
        let Some(bus_name) = bus_name else {
            let Some(fallback_bus) = &self.fallback_bus else {
                return Err(MessengerException::new(
                    ExceptionClass::InvalidArgument,
                    "Envelope is missing a BusNameStamp and no fallback message bus is configured on RoutableMessageBus.",
                )
                .into());
            };
            return fallback_bus.dispatch(envelope, stamps);
        };
        self.get_message_bus(&bus_name)?.dispatch(envelope, stamps)
    }
}
