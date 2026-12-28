//! Port of Symfony\Component\Mailer\Transport\SendmailTransportFactory.php:
//! `sendmail://` and `sendmail+smtp://` DSNs (option `command`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/SendmailTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Error, Result};
use crate::transport::abstract_transport_factory::AbstractTransportFactory;
use crate::transport::dsn::Dsn;
use crate::transport::sendmail_transport::SendmailTransport;
use crate::transport::transport_factory_interface::TransportFactoryInterface;
use crate::transport::transport_interface::SharedTransport;

const SCHEMES: &[&str] = &["sendmail", "sendmail+smtp"];

/// `final class SendmailTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SendmailTransportFactory {
    base: AbstractTransportFactory,
}

impl SendmailTransportFactory {
    /// `SendmailTransportFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Transport\\SendmailTransportFactory";

    /// `new SendmailTransportFactory($dispatcher, $client, $logger)`.
    pub fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }

    /// `create($dsn)`, as the `SendmailTransport` it is.
    ///
    /// # Errors
    ///
    /// The `UnsupportedSchemeException` of another scheme, and the
    /// `InvalidArgumentException` of a command without `-bs` or `-t`.
    pub fn create_sendmail(&self, dsn: &Dsn) -> Result<SendmailTransport> {
        if !SCHEMES.contains(&dsn.get_scheme()) {
            return Err(Error::unsupported_scheme(dsn, Some("sendmail"), SCHEMES));
        }
        let command = dsn.get_option("command", Value::Null);
        let command = if command.is_null() {
            None
        } else {
            command
                .to_php_string()
                .map(|c| c.to_string_lossy().into_owned())
        };
        SendmailTransport::new(
            command.as_deref(),
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
        )
    }
}

impl TransportFactoryInterface for SendmailTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_sendmail(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, SCHEMES)
    }
}
