//! Port of Symfony\Component\Mailer\Bridge\Amazon\Transport\SesTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-mailer Transport/SesTransportFactory.php

use std::sync::Arc;

use async_aws_core::configuration::Configuration;
use async_aws_ses::SesClient;
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::ses_http_async_aws_transport::aws_exception;
use super::{SesApiAsyncAwsTransport, SesHttpAsyncAwsTransport, SesSmtpTransport};

/// `final class SesTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SesTransportFactory {
    base: AbstractTransportFactory,
}

const SUPPORTED_SCHEMES: [&str; 5] = ["ses", "ses+api", "ses+https", "ses+smtp", "ses+smtps"];

impl SesTransportFactory {
    /// `new SesTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }

    /// `new SesClient(Configuration::create($options), null, $this->client,
    /// $this->logger)` of the DSN.
    fn ses_client(&self, dsn: &Dsn) -> Result<SesClient> {
        let region = dsn.get_option("region", Value::Null);
        let mut options = PhpArray::new();
        options.insert(
            "region",
            if region.is_truthy() {
                region
            } else {
                Value::from("eu-west-1")
            },
        );
        options.insert("accessKeyId", optional(dsn.get_user()));
        options.insert("accessKeySecret", optional(dsn.get_password()));
        if dsn.get_host() != "default" {
            let port = match dsn.get_port(None) {
                Some(port) if port != 0 => format!(":{port}"),
                _ => String::new(),
            };
            options.insert(
                "endpoint",
                Value::from(format!("https://{}{port}", dsn.get_host())),
            );
        }
        let session_token = dsn.get_option("session_token", Value::Null);
        if !session_token.is_null() {
            options.insert("sessionToken", session_token);
        }

        let configuration = Configuration::create(&options).map_err(aws_exception)?;
        SesClient::new(
            configuration,
            None,
            self.base.client.clone(),
            self.base.logger.clone(),
        )
        .map_err(aws_exception)
    }

    /// `ses+smtp` and `ses+smtps`.
    fn create_smtp(&self, dsn: &Dsn) -> Result<SesSmtpTransport> {
        let region = text(&dsn.get_option("region", Value::Null));
        let port = dsn.get_port(None).unwrap_or(465);
        let transport = SesSmtpTransport::new(
            AbstractTransportFactory::get_user(dsn)?,
            AbstractTransportFactory::get_password(dsn)?,
            region.as_deref(),
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
            dsn.get_host(),
            port,
        );

        if !dsn.get_option("require_tls", Value::Null).is_null() {
            transport.set_require_tls(dsn.get_boolean_option("require_tls", false));
        }

        let ping_threshold = dsn.get_option("ping_threshold", Value::Null);
        if !ping_threshold.is_null() {
            transport.set_ping_threshold(ops::to_int(&ping_threshold));
        }

        Ok(transport)
    }
}

/// A DSN part as an option value: `null` when it is not set.
fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// A string option, `None` for `null`.
fn text(value: &Value) -> Option<String> {
    if value.is_null() {
        return None;
    }
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

impl TransportFactoryInterface for SesTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        // $dsn->getOption('tenant') ?: null
        let tenant = dsn.get_option("tenant", Value::Null);
        let tenant = text(&tenant).filter(|_| tenant.is_truthy());

        if "ses+smtp" == scheme || "ses+smtps" == scheme {
            return Ok(Arc::new(
                self.create_smtp(dsn)?.set_tenant(tenant.as_deref()),
            ));
        }

        match scheme {
            "ses+api" => Ok(Arc::new(
                SesApiAsyncAwsTransport::new(
                    self.ses_client(dsn)?,
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )
                .set_tenant(tenant.as_deref()),
            )),
            "ses" | "ses+https" => Ok(Arc::new(
                SesHttpAsyncAwsTransport::new(
                    self.ses_client(dsn)?,
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )
                .set_tenant(tenant.as_deref()),
            )),
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("ses"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
