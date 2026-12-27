//! Port of Symfony\Component\Mailer\Bridge\Amazon\Transport\SesSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-mailer Transport/SesSmtpTransport.php

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Amazon\\Transport\\SesSmtpTransport";

/// `class SesSmtpTransport extends EsmtpTransport`.
#[derive(Debug)]
pub struct SesSmtpTransport {
    esmtp: EsmtpTransport,
    tenant: Option<String>,
}

impl SesSmtpTransport {
    /// `new SesSmtpTransport($username, $password, $region, $dispatcher,
    /// $logger, $host, $port)`: the host `default` is
    /// `email-smtp.<region>.amazonaws.com` (region `eu-west-1` by
    /// default); ports 465 and 2465 use implicit TLS, any other port
    /// requires STARTTLS.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        region: Option<&str>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        host: &str,
        port: i64,
    ) -> Self {
        let host = if host == "default" {
            // $region ?: 'eu-west-1'
            let region = region.filter(|r| !r.is_empty() && *r != "0");
            format!("email-smtp.{}.amazonaws.com", region.unwrap_or("eu-west-1"))
        } else {
            host.to_owned()
        };

        let tls = [465, 2465].contains(&port);

        let esmtp = EsmtpTransport::new(&host, port, Some(tls), dispatcher, logger, None, None)
            .with_class(CLASS);

        if !tls {
            esmtp.set_require_tls(true);
        }

        esmtp.set_username(username);
        esmtp.set_password(password);
        Self {
            esmtp,
            tenant: None,
        }
    }

    /// `setTenant($tenant)`.
    #[must_use]
    pub fn set_tenant(mut self, tenant: Option<&str>) -> Self {
        self.tenant = tenant.map(str::to_owned);
        self
    }

    /// `new SesSmtpTransport($username, $password)`: the defaults of the
    /// other arguments (host `default`, port 465).
    #[must_use]
    pub fn with_credentials(username: &str, password: &str) -> Self {
        Self::new(username, password, None, None, None, "default", 465)
    }

    /// `addSesHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` test): the metadata headers become one
    /// `X-SES-MESSAGE-TAGS` text header, and the tenant an
    /// `X-SES-TENANT` header.
    ///
    /// # Errors
    ///
    /// When the header cannot be added.
    pub fn add_ses_headers(&self, headers: &mut Headers) -> Result<()> {
        // the generator of all() walks a copy of the headers
        let metadata_headers: Vec<(String, String, Vec<u8>)> = headers
            .all()
            .filter_map(|(name, header)| {
                MetadataHeader::get_key(header).map(|key| {
                    let value = match header {
                        Header::Unstructured(h) => h.get_value().to_vec(),
                        _ => Vec::new(),
                    };
                    (name.to_owned(), key.to_owned(), value)
                })
            })
            .collect();

        let mut metadata = Vec::new();
        for (name, key, value) in metadata_headers {
            let mut entry = format!("{key}=").into_bytes();
            entry.extend_from_slice(&value);
            metadata.push(entry);
            headers.remove(&name);
        }

        if !metadata.is_empty() {
            headers.add_text_header("X-SES-MESSAGE-TAGS", metadata.join(&b", "[..]))?;
        }

        if let Some(tenant) = &self.tenant
            && !headers.has("X-SES-TENANT")
        {
            headers.add_text_header("X-SES-TENANT", tenant.as_str())?;
        }

        Ok(())
    }
}

impl TransportInterface for SesSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// SES headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(|headers| self.add_ses_headers(headers))
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

impl Deref for SesSmtpTransport {
    type Target = EsmtpTransport;

    fn deref(&self) -> &Self::Target {
        &self.esmtp
    }
}

impl fmt::Display for SesSmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.esmtp, f)
    }
}
