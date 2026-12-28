//! Port of Symfony\Component\Notifier\Bridge\Instagram\InstagramTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/instagram-notifier InstagramTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::ops::to_int;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::{text, validate_float};
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::InstagramTransport;

const SCHEME: &str = "instagram";
const DEFAULT_API_VERSION: &str = "v22.0";

/// `final class InstagramTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct InstagramTransportFactory {
    base: AbstractTransportFactory,
}

impl InstagramTransportFactory {
    /// `new InstagramTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `InstagramTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`, `MissingRequiredOptionException`, `InvalidArgumentException`.
    pub fn create_instagram(&self, dsn: &Dsn) -> Result<InstagramTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let access_token = AbstractTransportFactory::get_user(dsn)?;
        let user_id = text(&dsn.get_required_option("user_id")?);
        let api_version = text(&dsn.get_option("api_version", DEFAULT_API_VERSION.into()));
        let poll_attempts = filter_var(
            &dsn.get_option("poll_attempts", InstagramTransport::POLL_ATTEMPTS.into()),
            FILTER_VALIDATE_INT,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        )
        .ok()
        .filter(|value| !value.is_null());
        let poll_attempts = valid(poll_attempts, "poll_attempts", "an integer")?;
        let poll_delay = validate_float(
            &dsn.get_option("poll_delay", InstagramTransport::POLL_DELAY_SECONDS.into()),
        );
        let poll_delay = valid(poll_delay, "poll_delay", "a number")?;

        let transport = InstagramTransport::new(
            &access_token,
            &user_id,
            &api_version,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?
        .with_polling(to_int(&poll_attempts), poll_delay);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

/// `filter_var(...) ?? throw new InvalidArgumentException(...)`.
fn valid<T>(value: Option<T>, key: &str, kind: &str) -> Result<T> {
    value.ok_or_else(|| {
        Error::invalid_argument(format!(
            "Option \"{key}\" of the Instagram Notifier transport must be {kind}."
        ))
    })
}

impl TransportFactoryInterface for InstagramTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_instagram(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
