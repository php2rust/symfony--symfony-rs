//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\LinkedInTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier LinkedInTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::{LinkedInAuthorType, LinkedInTransport};

const SCHEME: &str = "linkedin";

/// `final class LinkedInTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct LinkedInTransportFactory {
    base: AbstractTransportFactory,
}

impl LinkedInTransportFactory {
    /// `new LinkedInTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `LinkedInTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_linked_in(&self, dsn: &Dsn) -> Result<LinkedInTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let auth_token = AbstractTransportFactory::get_user(dsn)?;
        let account_id = AbstractTransportFactory::get_password(dsn)?;
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);
        let author = dsn.get_option("author", Value::Null);
        let author_type = LinkedInAuthorType::from_dsn_option(match &author {
            Value::String(author) => author.to_str(),
            _ => None,
        })?;

        let transport = LinkedInTransport::new(
            &auth_token,
            &account_id,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?
        .with_author_type(author_type);
        transport
            .set_host(host)
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for LinkedInTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_linked_in(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
