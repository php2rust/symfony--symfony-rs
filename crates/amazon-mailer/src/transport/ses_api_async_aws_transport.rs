//! Port of Symfony\Component\Mailer\Bridge\Amazon\Transport\SesApiAsyncAwsTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-mailer Transport/SesApiAsyncAwsTransport.php

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use async_aws_core::exception::Error as AwsError;
use async_aws_ses::SesClient;
use async_aws_ses::input::SendEmailRequest;
use async_aws_ses::value_object::{
    Body, Content, Destination, EmailContent, Message as SesMessage, MessageHeader, Template,
};
use php2rs_compatibility_tools::value::{PhpArray, base64};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::api_support::json_or_throw;
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody, Headers};
use symfony_mime::message_converter::MessageConverter;
use symfony_mime::part::{Body as MimeBody, TextPart};
use symfony_mime::{Address, Email};

use super::ses_http_async_aws_transport::{
    SesHttpAsyncAwsTransport, aws_exception, header_value, lossy, ses_fields,
};

/// `class SesApiAsyncAwsTransport extends SesHttpAsyncAwsTransport
/// implements RemoteTemplateTransportInterface`.
#[derive(Debug, PartialEq)]
pub struct SesApiAsyncAwsTransport {
    http: SesHttpAsyncAwsTransport,
}

/// The headers that `getCustomHeaders()` leaves out.
const HEADERS_TO_BYPASS: [&str; 13] = [
    "from",
    "to",
    "cc",
    "bcc",
    "return-path",
    "subject",
    "reply-to",
    "sender",
    "content-type",
    "x-ses-configuration-set",
    "x-ses-source-arn",
    "x-ses-list-management-options",
    "x-ses-tenant",
];

impl SesApiAsyncAwsTransport {
    /// `SesApiAsyncAwsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Bridge\\Amazon\\Transport\\SesApiAsyncAwsTransport";

    /// `new SesApiAsyncAwsTransport($sesClient, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        ses_client: SesClient,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            http: SesHttpAsyncAwsTransport::new(ses_client, dispatcher, logger)
                .with_remote_templates(Self::CLASS),
        }
    }

    /// `setTenant($tenant)`.
    #[must_use]
    pub fn set_tenant(mut self, tenant: Option<&str>) -> Self {
        self.http = self.http.set_tenant(tenant);
        self
    }

    /// `getRequest($message)`: the simple message of an `Email` without
    /// attachments, else the raw message of the parent class.
    fn get_request(&self, message: &SentMessage) -> Result<SendEmailRequest> {
        let original_message = message.get_original_message();

        if !original_message.is_message() {
            // the raw endpoint takes the message as-is, the same way an email with attachments does
            return self.http.get_request(message, stringify_addresses);
        }

        let any_message = original_message.lock().clone();
        let email = match MessageConverter::to_email(any_message) {
            Ok(email) => email,
            Err(error) if error.is_a("Exception") => {
                return Err(Error::new(
                    Class::Runtime,
                    format!(
                        "Unable to send message with the \"{}\" transport: {}",
                        Self::CLASS,
                        error.message()
                    ),
                )
                .with_previous(Arc::new(error)));
            }
            Err(error) => return Err(error.into()),
        };

        let template = email.get_remote_template();
        if !email.get_attachments().is_empty() {
            if template.is_some() {
                return Err(Error::invalid_argument(
                    "The Amazon SES API does not support attachments when using a remote template.",
                ));
            }

            return self.http.get_request(message, stringify_addresses);
        }

        let envelope = message.get_envelope();
        let headers = email.get_headers();

        if template.is_some() && email.get_subject().is_some() {
            return Err(Error::invalid_argument(
                "Amazon SES does not support overriding the subject of a template; define the subject in the template itself.",
            ));
        }
        let mut destination = Destination {
            to_addresses: Some(stringify_addresses(&Self::get_recipients(
                &email, envelope,
            ))?),
            ..Destination::default()
        };
        let mut request = SendEmailRequest {
            from_email_address: Some(stringify_address(&Self::get_sender_from_headers(headers)?)?),
            ..SendEmailRequest::default()
        };

        let envelope_recipients = envelope.lock().get_recipients();
        let in_envelope = |addresses: Vec<Address>| -> Vec<Address> {
            addresses
                .into_iter()
                .filter(|address| {
                    envelope_recipients
                        .iter()
                        .any(|recipient| recipient.get_address() == address.get_address())
                })
                .collect()
        };
        let cc = in_envelope(email.get_cc());
        if !cc.is_empty() {
            destination.cc_addresses = Some(stringify_addresses(&cc)?);
        }
        let bcc = in_envelope(email.get_bcc());
        if !bcc.is_empty() {
            destination.bcc_addresses = Some(stringify_addresses(&bcc)?);
        }
        let reply_to = email.get_reply_to();
        if !reply_to.is_empty() {
            request.reply_to_addresses = Some(stringify_addresses(&reply_to)?);
        }
        let fields = ses_fields(headers)?;
        request.configuration_set_name = fields.configuration_set_name;
        request.from_email_address_identity_arn = fields.source_arn;
        request.list_management_options = fields.list_management_options;
        if let Some(return_path) = email.get_return_path() {
            request.feedback_forwarding_email_address = Some(lossy(return_path.to_string()?));
        }

        request.tenant_name = self.http.get_tenant(headers)?;

        let custom_headers =
            Some(Self::get_custom_headers(headers)?).filter(|headers| !headers.is_empty());

        request.email_tags = fields.email_tags;
        request.destination = Some(destination);
        request.content = Some(if let Some(template) = template {
            EmailContent {
                template: Some(Template {
                    template_name: Some(template.get_reference().to_owned()),
                    template_data: Some(template_data(template.get_variables())?),
                    headers: custom_headers,
                    ..Template::default()
                }),
                ..EmailContent::default()
            }
        } else {
            EmailContent {
                simple: Some(Self::simple_message(&email, custom_headers)?),
                ..EmailContent::default()
            }
        });

        Ok(request)
    }

    /// The `Simple` content of an email without a template.
    fn simple_message(email: &Email, headers: Option<Vec<MessageHeader>>) -> Result<SesMessage> {
        let subject = email
            .get_subject()
            .ok_or_else(|| aws_exception(missing_data()))?;
        let content = |data: Vec<u8>, charset: Option<&str>| Content {
            data: lossy(data),
            charset: charset.map(str::to_owned),
        };

        Ok(SesMessage {
            subject: Content {
                data: lossy(subject),
                charset: Some("utf-8".to_owned()),
            },
            body: Body {
                text: read_body(email.get_text_body())?
                    .map(|text| content(text, email.get_text_charset())),
                html: read_body(email.get_html_body())?
                    .map(|html| content(html, email.get_html_charset())),
            },
            headers,
            ..SesMessage::default()
        })
    }

    /// `getRecipients($email, $envelope)`: the envelope's recipients that
    /// are not a `Cc` or `Bcc` address of the email.
    ///
    /// PHP leaves out the envelope's `Address` objects that are the
    /// email's `Cc` and `Bcc` objects (`in_array(..., true)`). They are
    /// the envelope's own recipients when it takes them from the message
    /// (`Envelope::recipients_from_message()`): the `Cc` and `Bcc`
    /// entries after the `To` ones.
    fn get_recipients(email: &Email, envelope: &EnvelopeRef) -> Vec<Address> {
        let email_recipients: Vec<Address> =
            email.get_cc().into_iter().chain(email.get_bcc()).collect();
        let to = email.get_to();
        // Envelope::setRecipients() copies the addresses, so they are also compared by value, except "To" addresses
        let email_recipient_addresses: Vec<&[u8]> = email_recipients
            .iter()
            .map(Address::get_address)
            .filter(|address| !to.iter().any(|t| t.get_address() == *address))
            .collect();

        let envelope = envelope.lock();
        let mut recipients = envelope.get_recipients();
        if envelope.recipients_from_message() {
            let own = recipients.len().saturating_sub(email_recipients.len());
            recipients.truncate(own);
        }

        recipients
            .into_iter()
            .filter(|address| !email_recipient_addresses.contains(&address.get_address()))
            .collect()
    }

    /// `getCustomHeaders($headers)`: SES takes printable ASCII header
    /// values only, so other values are RFC 2047 base64 words.
    fn get_custom_headers(headers: &Headers) -> Result<Vec<MessageHeader>> {
        let mut headers_prepared = Vec::new();

        for (name, header) in headers.all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            if MetadataHeader::is(header) {
                continue;
            }

            let mut value = header.get_body_as_string()?;

            // AWS SES Simple message headers only accept printable ASCII (char codes 32-126).
            // getBodyAsString() may produce encoded words with \r\n line folding, so we
            // re-encode using RFC 2047 base64 encoding when non-printable characters are present.
            if value.iter().any(|b| !(0x20..=0x7e).contains(b)) {
                value =
                    format!("=?UTF-8?B?{}?=", base64::encode(&header_value(header))).into_bytes();
            }

            headers_prepared.push(MessageHeader {
                name: header.get_name().to_owned(),
                value: lossy(value),
            });
        }

        Ok(headers_prepared)
    }

    /// `getSenderFromHeaders($headers)`.
    fn get_sender_from_headers(headers: &Headers) -> Result<Address> {
        if let Some(HeaderBody::Address(sender)) = headers.get_header_body("Sender") {
            return Ok(sender);
        }
        if let Some(HeaderBody::Addresses(from)) = headers.get_header_body("From")
            && let Some(first) = from.into_iter().next()
        {
            return Ok(first);
        }
        if let Some(Header::Path(return_path)) = headers.get("Return-Path") {
            return Ok(return_path.get_address().clone());
        }

        Err(Error::logic(
            "Unable to determine the sender of the message.",
        ))
    }
}

/// `readBody($body)`: a body that is not empty. Upstream throws for a
/// resource that cannot be read again; a stream of this port keeps its
/// bytes, so it gives them again.
fn read_body(body: Option<&MimeBody>) -> Result<Option<Vec<u8>>> {
    let body = match body {
        Some(MimeBody::String(body)) => body.clone(),
        Some(body) => TextPart::new(body.clone(), None, "plain", None)?.get_body()?,
        None => return Ok(None),
    };
    Ok(Some(body).filter(|body| !body.is_empty()))
}

/// `json_encode($template->getVariables() ?: new \stdClass(),
/// \JSON_THROW_ON_ERROR)`.
fn template_data(variables: &PhpArray) -> Result<String> {
    if variables.is_empty() {
        return Ok("{}".to_owned());
    }
    json_or_throw(variables)
}

/// `new Content(['Data' => null])`.
fn missing_data() -> AwsError {
    AwsError::invalid_argument("Missing required field \"Data\".")
}

/// `stringifyAddresses($addresses)`.
fn stringify_addresses(addresses: &[Address]) -> Result<Vec<String>> {
    addresses.iter().map(stringify_address).collect()
}

/// `stringifyAddress($a)`: AWS does not support UTF-8 names, so such a
/// name is an RFC 2047 base64 word.
fn stringify_address(a: &Address) -> Result<String> {
    let name = a.get_name();
    if name
        .iter()
        .any(|b| matches!(b, 0x00..=0x08 | 0x10..=0x19 | 0x7F..=0xFF | b'\r' | b'\n'))
    {
        return Ok(format!(
            "=?UTF-8?B?{}?= <{}>",
            base64::encode(name),
            lossy(a.get_encoded_address()?)
        ));
    }

    Ok(lossy(a.to_string()?))
}

impl Deref for SesApiAsyncAwsTransport {
    type Target = SesHttpAsyncAwsTransport;

    fn deref(&self) -> &Self::Target {
        &self.http
    }
}

impl fmt::Display for SesApiAsyncAwsTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ses+api://{}@{}",
            self.http.access_key_id(),
            self.http.host()
        )
    }
}

impl TransportInterface for SesApiAsyncAwsTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.http
            .send_with(&self.to_string(), message, envelope, |sent_message| {
                self.get_request(sent_message)
            })
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        self.http.abstract_transport()
    }
}
