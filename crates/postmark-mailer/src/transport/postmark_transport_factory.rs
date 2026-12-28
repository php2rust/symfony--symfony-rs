//! Port of Symfony\Component\Mailer\Bridge\Postmark\Transport\PostmarkTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer Transport/PostmarkTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{PostmarkApiTransport, PostmarkSmtpTransport};

/// `final class PostmarkTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct PostmarkTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "postmark",
    "postmark+api",
    "postmark+smtp",
    "postmark+smtps",
];

impl PostmarkTransportFactory {
    /// `new PostmarkTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for PostmarkTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let user = AbstractTransportFactory::get_user(dsn)?;
        // $dsn->getOption('message_stream'): null when not set
        let message_stream = match dsn.get_option("message_stream", Value::Null) {
            Value::Null => None,
            message_stream => Some(text(&message_stream)),
        };

        if "postmark+api" == scheme {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let mut transport = PostmarkApiTransport::new(
                user,
                self.base.client.clone(),
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )?
            .set_host(host)
            .set_port(dsn.get_port(None));
            if let Some(message_stream) = message_stream {
                transport = transport.set_message_stream(message_stream);
            }

            return Ok(Arc::new(transport));
        }

        if ["postmark+smtp", "postmark+smtps", "postmark"].contains(&scheme) {
            let mut transport = PostmarkSmtpTransport::new(
                user,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            if let Some(message_stream) = message_stream {
                transport = transport.set_message_stream(message_stream);
            }

            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("postmark"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
