//! Port of Symfony\Component\Notifier\Bridge\Instagram\InstagramTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/instagram-notifier InstagramTransportFactory.php

use std::sync::Arc;

use php_value::Value;
use php_value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_FLOAT, FILTER_VALIDATE_INT, filter_var,
};
use php_value::ops::{to_float, to_int};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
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
        let poll_attempts = poll_option(
            dsn,
            "poll_attempts",
            InstagramTransport::POLL_ATTEMPTS,
            FILTER_VALIDATE_INT,
            "an integer",
        )?;
        let poll_delay = poll_option(
            dsn,
            "poll_delay",
            InstagramTransport::POLL_DELAY_SECONDS,
            FILTER_VALIDATE_FLOAT,
            "a number",
        )?;

        let transport = InstagramTransport::new(
            &access_token,
            &user_id,
            &api_version,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?
        .with_polling(to_int(&poll_attempts), to_float(&poll_delay));
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

/// `filter_var($dsn->getOption($key, $default), $filter,
/// FILTER_NULL_ON_FAILURE) ?? throw ...`.
fn poll_option(
    dsn: &Dsn,
    key: &str,
    default: impl Into<Value>,
    filter: i64,
    kind: &str,
) -> Result<Value> {
    let value = filter_var(
        &dsn.get_option(key, default.into()),
        filter,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    )
    .unwrap_or(Value::Null);
    if value.is_null() {
        return Err(Error::invalid_argument(format!(
            "Option \"{key}\" of the Instagram Notifier transport must be {kind}."
        )));
    }

    Ok(value)
}

impl TransportFactoryInterface for InstagramTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_instagram(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
