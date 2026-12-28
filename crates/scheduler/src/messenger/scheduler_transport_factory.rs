//! Port of Messenger/SchedulerTransportFactory.php: `schedule://<name>`
//! DSNs give a [`SchedulerTransport`] over the named schedule.
//!
//! Upstream: symfony/scheduler Messenger/SchedulerTransportFactory.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::url::parse_url;
use symfony_clock::{Clock, SharedClock};
use symfony_messenger::container::ContainerInterface;
use symfony_messenger::exception::Result as MessengerResult;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::scheduler_transport::SchedulerTransport;
use super::throwable::SchedulerThrowable;
use crate::exception::{Error, Result};
use crate::generator::MessageGenerator;
use crate::schedule_provider_interface::ScheduleProviderInterface;

/// The schedule providers by schedule name (a service locator).
pub type ScheduleProviders = Arc<dyn ContainerInterface<dyn ScheduleProviderInterface>>;

/// `SchedulerTransportFactory`.
pub struct SchedulerTransportFactory {
    schedule_providers: ScheduleProviders,
    clock: SharedClock,
    use_messenger_routing: Option<bool>,
}

impl fmt::Debug for SchedulerTransportFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SchedulerTransportFactory")
            .finish_non_exhaustive()
    }
}

impl SchedulerTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransportFactory";

    /// `new SchedulerTransportFactory($scheduleProviders, $clock,
    /// $useMessengerRouting)`; the clock is a new `Clock` when `None`, and
    /// the transports get `$useMessengerRouting` (see
    /// [`SchedulerTransport::new`]).
    pub fn new(
        schedule_providers: ScheduleProviders,
        clock: Option<SharedClock>,
        use_messenger_routing: Option<bool>,
    ) -> Self {
        super::scheduled_stamp::register_classes();
        Self {
            schedule_providers,
            clock: clock.unwrap_or_else(|| Arc::new(Clock::new(None, None))),
            use_messenger_routing,
        }
    }

    /// `createTransport($dsn, $options, $serializer)` as the
    /// [`SchedulerTransport`] (the options and the serializer are not
    /// used).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN without a name, a DSN
    /// `parse_url()` refuses, or a schedule that is not found.
    pub fn create(&self, dsn: &str) -> Result<SchedulerTransport> {
        if dsn == "schedule://" {
            return Err(Error::invalid_argument(
                "The Schedule DSN must contains a name, e.g. \"schedule://default\".",
            ));
        }
        let Some(url) = parse_url(dsn.as_bytes()) else {
            return Err(Error::invalid_argument(format!(
                "The given Schedule DSN \"{dsn}\" is invalid."
            )));
        };
        // `has(null)` reads the missing host as ''.
        let schedule_name = url.host.map_or_else(String::new, |host| {
            String::from_utf8_lossy(&host).into_owned()
        });
        let provider = self
            .schedule_providers
            .get(&schedule_name)
            .filter(|_| self.schedule_providers.has(&schedule_name))
            .ok_or_else(|| {
                Error::invalid_argument(format!("The schedule \"{schedule_name}\" is not found."))
            })?;
        Ok(SchedulerTransport::new(
            Box::new(MessageGenerator::new(
                provider,
                schedule_name,
                Some(Arc::clone(&self.clock)),
                None,
            )),
            self.use_messenger_routing,
        ))
    }
}

impl TransportFactoryInterface for SchedulerTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        _options: &PhpArray,
        _serializer: Arc<dyn SerializerInterface>,
    ) -> MessengerResult<Transport> {
        self.create(dsn)
            .map(|transport| Arc::new(transport) as Transport)
            .map_err(SchedulerThrowable::throwable)
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("schedule://")
    }
}
