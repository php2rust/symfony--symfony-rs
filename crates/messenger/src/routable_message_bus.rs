//! Port of Symfony\Component\Messenger\RoutableMessageBus.php: dispatches
//! an envelope on the bus its `BusNameStamp` names.
//!
//! The buses come from a [`ContainerInterface`] of buses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger RoutableMessageBus.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;

use crate::Envelope;
use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::message_bus::MessageBusInterface;
use crate::stamp::{BusNameStamp, Stamp};

/// The container of buses.
pub type BusLocator = dyn ContainerInterface<dyn MessageBusInterface>;

/// `RoutableMessageBus`.
pub struct RoutableMessageBus {
    bus_locator: Arc<BusLocator>,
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
        bus_locator: Arc<BusLocator>,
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

/// What `messenger:consume` uses of a `RoutableMessageBus` (a test may
/// give a mock of the class).
pub trait RoutableMessageBusInterface: MessageBusInterface {
    /// `getMessageBus($busName)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown bus.
    fn get_message_bus(&self, bus_name: &str) -> Result<Arc<dyn MessageBusInterface>>;
}

impl RoutableMessageBusInterface for RoutableMessageBus {
    fn get_message_bus(&self, bus_name: &str) -> Result<Arc<dyn MessageBusInterface>> {
        Self::get_message_bus(self, bus_name)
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
