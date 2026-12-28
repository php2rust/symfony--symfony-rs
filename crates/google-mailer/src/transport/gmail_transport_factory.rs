//! Port of Symfony\Component\Mailer\Bridge\Google\Transport\GmailTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-mailer Transport/GmailTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use symfony_http_client::HttpClient;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{GmailApiTransport, GmailSmtpTransport};
use crate::TokenManager;

/// `final class GmailTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct GmailTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = ["gmail", "gmail+smtp", "gmail+smtps", "gmail+api"];

impl GmailTransportFactory {
    /// `new GmailTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for GmailTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        if !SUPPORTED_SCHEMES.contains(&dsn.get_scheme()) {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("gmail"),
                &SUPPORTED_SCHEMES,
            ));
        }

        if "gmail+api" != dsn.get_scheme() {
            return Ok(Arc::new(GmailSmtpTransport::new(
                AbstractTransportFactory::get_user(dsn)?,
                AbstractTransportFactory::get_password(dsn)?,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )));
        }

        let user_email = dsn.get_option("user", Value::Null);
        if user_email.is_null() {
            return Err(Error::new(
                Class::IncompleteDsn,
                "Transport \"gmail+api\" requires the \"user\" option to specify the email address to send from.",
            ));
        }
        let user_email = text(&user_email);

        let service_account_email = AbstractTransportFactory::get_user(dsn)?;
        let private_key = AbstractTransportFactory::get_password(dsn)?;

        // The private key must be base64-encoded in the DSN to avoid parsing issues
        let private_key = base64::decode_strict(private_key.as_bytes()).ok_or_else(|| {
            Error::new(
                Class::IncompleteDsn,
                "Transport \"gmail+api\" requires a valid base64-encoded private key.",
            )
        })?;

        let client: SharedHttpClient = match &self.base.client {
            Some(client) => client.clone(),
            None => Arc::new(
                HttpClient::create(PhpArray::new(), 6, 50)
                    .map_err(|e| Error::from_throwable(Box::new(e)))?,
            ),
        };

        let token_manager = TokenManager::new(
            service_account_email,
            private_key,
            user_email.as_str(),
            client.clone(),
        );

        Ok(Arc::new(GmailApiTransport::new(
            token_manager,
            user_email,
            Some(client),
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
        )?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
