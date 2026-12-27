//! Port of Symfony\Component\Notifier\Bridge\ContactEveryone\ContactEveryoneTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/contact-everyone-notifier ContactEveryoneTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::ContactEveryoneTransport;

const SCHEMES: [&str; 1] = ["contact-everyone"];

/// `final class ContactEveryoneTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ContactEveryoneTransportFactory {
    base: AbstractTransportFactory,
}

impl ContactEveryoneTransportFactory {
    /// `new ContactEveryoneTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `ContactEveryoneTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_contact_everyone(&self, dsn: &Dsn) -> Result<ContactEveryoneTransport> {
        if dsn.get_scheme() != "contact-everyone" {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("contact-everyone"),
                &SCHEMES,
            ));
        }

        let token = AbstractTransportFactory::get_user(dsn)?;
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let diffusion_name = dsn.get_string_option("diffusionname");
        let category = dsn.get_string_option("category");

        let transport = ContactEveryoneTransport::new(
            &token,
            diffusion_name.as_deref(),
            category.as_deref(),
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for ContactEveryoneTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_contact_everyone(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
