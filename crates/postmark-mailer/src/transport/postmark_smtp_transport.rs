//! Port of Symfony\Component\Mailer\Bridge\Postmark\Transport\PostmarkSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer Transport/PostmarkSmtpTransport.php

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\PostmarkSmtpTransport";

/// `class PostmarkSmtpTransport extends EsmtpTransport`.
#[derive(Debug)]
pub struct PostmarkSmtpTransport {
    esmtp: EsmtpTransport,
    message_stream: Option<String>,
}

/// What `addPostmarkHeaders()` does with one header of the walked copy.
enum Change {
    Tag(String, Vec<u8>),
    Metadata(String, String, Vec<u8>),
}

impl PostmarkSmtpTransport {
    /// `new PostmarkSmtpTransport($id, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        id: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.postmarkapp.com",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS)
        .with_tracking_headers(Self::add_tracking_headers);
        esmtp.set_require_tls(true);
        esmtp.set_username(id);
        esmtp.set_password(id);
        Self {
            esmtp,
            message_stream: None,
        }
    }

    /// `setMessageStream($messageStream)`.
    #[must_use]
    pub fn set_message_stream(mut self, message_stream: impl Into<String>) -> Self {
        self.message_stream = Some(message_stream.into());
        self
    }

    /// `addTrackingHeaders($headers)` (protected; public here for upstream's
    /// `ReflectionMethod` tests): an explicit `X-PM-Track*` header wins over
    /// the generic one.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_tracking_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        TrackingHeader::replace_with_native(
            headers,
            ("X-PM-TrackOpens", ["true", "false"]),
            ("X-PM-TrackLinks", ["HtmlAndText", "None"]),
        )
    }

    /// `addPostmarkHeaders($message)` (private; public here for
    /// upstream's `ReflectionMethod` tests): the tag and metadata headers
    /// become `X-PM-*` text headers.
    ///
    /// # Errors
    ///
    /// When the message has more than one tag, or a header cannot be
    /// added.
    pub fn add_postmark_headers(&self, headers: &mut Headers) -> Result<()> {
        headers.add_text_header("X-PM-KeepID", "true")?;

        // the generator of all() walks a copy of the headers
        let changes: Vec<Change> = headers
            .all()
            .filter_map(|(name, header)| {
                let value = match header {
                    Header::Unstructured(h) => h.get_value().to_vec(),
                    _ => Vec::new(),
                };
                if TagHeader::is(header) {
                    Some(Change::Tag(name.to_owned(), value))
                } else {
                    MetadataHeader::get_key(header)
                        .map(|key| Change::Metadata(name.to_owned(), key.to_owned(), value))
                }
            })
            .collect();
        for change in changes {
            match change {
                Change::Tag(name, value) => {
                    if headers.has("X-PM-Tag") {
                        return Err(Error::transport(
                            "Postmark only allows a single tag per email.",
                        ));
                    }

                    headers.add_text_header("X-PM-Tag", value)?;
                    headers.remove(&name);
                }
                Change::Metadata(name, key, value) => {
                    headers.add_text_header(&format!("X-PM-Metadata-{key}"), value)?;
                    headers.remove(&name);
                }
            }
        }

        if let Some(message_stream) = &self.message_stream
            && !headers.has("X-PM-Message-Stream")
        {
            headers.add_text_header("X-PM-Message-Stream", message_stream)?;
        }

        Ok(())
    }
}

impl TransportInterface for PostmarkSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// Postmark headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(|headers| self.add_postmark_headers(headers))
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

/// `assertEquals()` of two transports.
impl PartialEq for PostmarkSmtpTransport {
    fn eq(&self, other: &Self) -> bool {
        self.to_string() == other.to_string()
            && self.esmtp.get_username() == other.esmtp.get_username()
            && self.esmtp.get_password() == other.esmtp.get_password()
            && self.message_stream == other.message_stream
    }
}

impl Deref for PostmarkSmtpTransport {
    type Target = EsmtpTransport;

    fn deref(&self) -> &Self::Target {
        &self.esmtp
    }
}

impl fmt::Display for PostmarkSmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.esmtp, f)
    }
}
