//! Port of Symfony\Component\Mailer\Bridge\Google\Transport\GmailApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-mailer Transport/GmailApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{at, text};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};
use symfony_mime::{Address, Email};

use crate::TokenManager;
use crate::token_manager::base64_url_encode;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Google\\Transport\\GmailApiTransport";

/// `final class GmailApiTransport extends AbstractApiTransport`.
pub struct GmailApiTransport {
    api: AbstractApiTransport,
    token_manager: TokenManager,
    user_email: String,
}

impl GmailApiTransport {
    /// `new GmailApiTransport($tokenManager, $userEmail, $client,
    /// $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        token_manager: TokenManager,
        user_email: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            token_manager,
            user_email: user_email.into(),
        })
    }

    fn do_send_api(
        &self,
        sent_message: &mut SentMessage,
        email: &Email,
        envelope: &EnvelopeRef,
    ) -> Result<Response> {
        let endpoint = format!(
            "https://gmail.googleapis.com/gmail/v1/users/{}/messages/send",
            self.user_email
        );

        let mut headers = email.get_prepared_headers()?;
        apply_envelope(&mut headers, &envelope.lock().get_recipients())?;

        // getPreparedHeaders() works on a clone and generates a Message-ID when the email
        // has none, so it would differ from the one SentMessage already settled on
        if !email.get_headers().has("Message-ID") {
            headers.remove("Message-ID");
            headers.add_id_header("Message-ID", [sent_message.get_message_id()])?;
        }

        let mut raw_message = headers.to_string()?;
        raw_message.extend(email.get_body()?.to_string()?);

        let mut json = PhpArray::new();
        json.insert("raw", Value::from(base64_url_encode(&raw_message)));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(json));
        options.insert("auth_bearer", Value::from(self.token_manager.get_token()?));
        let response = self
            .api
            .http
            .client()
            .request("POST", endpoint.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the Gmail API server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let content = response
                .get_content(false)
                .map_err(|e| Error::from_throwable(Box::new(e)))?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send email via Gmail API: {} (code {status_code}).",
                    content.to_string_lossy()
                ),
                response,
            ));
        }

        let result = response
            .to_array(true)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        // Set the message ID from Gmail's response
        let id = at(&result, "id");
        if !id.is_null() {
            sent_message.set_message_id(text(id));
        }

        Ok(response)
    }
}

/// `strtolower($address->getAddress())`.
fn lower(address: &Address) -> Vec<u8> {
    address.get_address().to_ascii_lowercase()
}

/// `applyEnvelope($headers, $envelope)`: the Gmail API takes the recipients
/// from the raw message, so the envelope is written into its headers. The
/// addresses that the envelope drops are removed from `To` and `Cc`, and the
/// ones that it adds travel in `Bcc`, which Gmail honors and strips from the
/// delivered message. The envelope sender cannot be expressed: Gmail sends
/// as the impersonated user.
fn apply_envelope(headers: &mut Headers, recipients: &[Address]) -> Result<()> {
    let wanted: Vec<Vec<u8>> = recipients.iter().map(lower).collect();
    let mut kept: Vec<Vec<u8>> = Vec::new();

    for name in ["To", "Cc"] {
        let Some(Header::MailboxList(header)) = headers.get(name) else {
            continue;
        };

        let mut addresses = header.get_addresses();
        addresses.retain(|address| wanted.contains(&lower(address)));
        headers.remove(name);

        if !addresses.is_empty() {
            kept.extend(addresses.iter().map(lower));
            headers.add_mailbox_list_header(name, addresses)?;
        }
    }

    let bcc: Vec<Address> = recipients
        .iter()
        .filter(|address| !kept.contains(&lower(address)))
        .cloned()
        .collect();
    if !bcc.is_empty() {
        headers.add_mailbox_list_header("Bcc", bcc)?;
    }

    Ok(())
}

impl fmt::Display for GmailApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "gmail+api://{}", self.user_email)
    }
}

impl TransportInterface for GmailApiTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.api.send(
            &self.to_string(),
            CLASS,
            message,
            envelope,
            |sent_message, email, envelope| self.do_send_api(sent_message, &email, &envelope),
        )
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.api.http.base)
    }
}
