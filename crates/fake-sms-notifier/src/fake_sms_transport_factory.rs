//! Port of Symfony\Component\Notifier\Bridge\FakeSms\FakeSmsTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/fake-sms-notifier FakeSmsTransportFactory.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::MailerInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::{FakeSmsEmailTransport, FakeSmsLoggerTransport};

const SCHEMES: [&str; 2] = ["fakesms+email", "fakesms+logger"];

/// `final class FakeSmsTransportFactory extends AbstractTransportFactory`.
#[derive(Clone, Default)]
pub struct FakeSmsTransportFactory {
    base: AbstractTransportFactory,
    mailer: Option<Arc<dyn MailerInterface>>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for FakeSmsTransportFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeSmsTransportFactory")
            .field("base", &self.base)
            .field("mailer", &self.mailer.is_some())
            .field("logger", &self.logger.is_some())
            .finish()
    }
}

/// `throwMissingDependencyException($scheme, $missingDependency,
/// $suggestedPackage)`.
fn missing_dependency(scheme: &str, missing_dependency: &str, suggested_package: &str) -> Error {
    Error::logic(format!(
        "Cannot create a transport for scheme \"{scheme}\" without providing an implementation of \"{missing_dependency}\". Try running \"composer require \"{suggested_package}\"\"."
    ))
}

impl FakeSmsTransportFactory {
    /// `new FakeSmsTransportFactory($mailer, $logger, $dispatcher,
    /// $client)`.
    #[must_use]
    pub fn new(
        mailer: Option<Arc<dyn MailerInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
            mailer,
            logger,
        }
    }

    /// `create($dsn)`: a `FakeSmsEmailTransport` or a
    /// `FakeSmsLoggerTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `MissingRequiredOptionException`, and a
    /// `LogicException` when the mailer or the logger is missing.
    pub fn create_fake_sms(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();

        if "fakesms+email" == scheme {
            let Some(mailer) = &self.mailer else {
                return Err(missing_dependency(
                    scheme,
                    "Symfony\\Component\\Mailer\\MailerInterface",
                    "symfony/mailer",
                ));
            };

            let mailer_transport = dsn.get_host();
            let to = text(&dsn.get_required_option("to")?);
            let from = text(&dsn.get_required_option("from")?);

            let transport = FakeSmsEmailTransport::new(
                Arc::clone(mailer),
                &to,
                &from,
                self.base.client().cloned(),
                self.base.dispatcher().cloned(),
            )?;
            transport.set_host(Some(mailer_transport));
            return Ok(Arc::new(transport));
        }

        if "fakesms+logger" == scheme {
            let Some(logger) = &self.logger else {
                return Err(missing_dependency(
                    scheme,
                    "Psr\\Log\\LoggerInterface",
                    "psr/log",
                ));
            };

            return Ok(Arc::new(FakeSmsLoggerTransport::new(
                Arc::clone(logger),
                self.base.client().cloned(),
                self.base.dispatcher().cloned(),
            )?));
        }

        Err(Error::unsupported_scheme(dsn, Some("fakesms"), &SCHEMES))
    }
}

impl TransportFactoryInterface for FakeSmsTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        self.create_fake_sms(dsn)
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
