//! Port of Symfony\Component\Notifier\Bridge\SpotHit\SpotHitTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/spot-hit-notifier SpotHitTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SpotHitTransport;

const SCHEME: &str = "spothit";

/// `final class SpotHitTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SpotHitTransportFactory {
    base: AbstractTransportFactory,
}

/// `filter_var($dsn->getOption($key, '-'), $filter, FILTER_NULL_ON_FAILURE)`.
fn filtered(dsn: &Dsn, key: &str, filter: i64) -> Value {
    filter_var(
        &dsn.get_option(key, Value::from("-")),
        filter,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    )
    .unwrap_or(Value::Null)
}

impl SpotHitTransportFactory {
    /// `new SpotHitTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `SpotHitTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_spot_hit(&self, dsn: &Dsn) -> Result<SpotHitTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let token = AbstractTransportFactory::get_user(dsn)?;
        let from = dsn.get_string_option("from");
        let sms_long = match filtered(dsn, "smslong", FILTER_VALIDATE_BOOL) {
            Value::Bool(sms_long) => Some(sms_long),
            _ => None,
        };
        let sms_long_nbr = match filtered(dsn, "smslongnbr", FILTER_VALIDATE_INT) {
            Value::Int(sms_long_nbr) => Some(sms_long_nbr),
            _ => None,
        };
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = SpotHitTransport::new(
            &token,
            from.as_deref(),
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        transport.set_sms_long(sms_long).set_long_nbr(sms_long_nbr);
        Ok(transport)
    }
}

impl TransportFactoryInterface for SpotHitTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_spot_hit(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
