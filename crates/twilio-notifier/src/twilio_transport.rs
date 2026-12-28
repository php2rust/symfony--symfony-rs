//! Port of Symfony\Component\Notifier\Bridge\Twilio\TwilioTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twilio-notifier TwilioTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, preg_match, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::TwilioOptions;

const HOST: &str = "api.twilio.com";

/// `final class TwilioTransport extends AbstractTransport`.
pub struct TwilioTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    account_sid: String,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for TwilioTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TwilioTransport")
            .field("account_sid", &self.account_sid)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl TwilioTransport {
    /// `TwilioTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Twilio\\TwilioTransport";

    /// `new TwilioTransport($accountSid, $authToken, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        account_sid: &str,
        auth_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            account_sid: account_sid.to_owned(),
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("twilio://{}?from={}", self.get_endpoint(), self.from)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, TwilioOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let given = sms.get_from();
        let from = if given.is_empty() || given == "0" {
            self.from.clone()
        } else {
            given
        };

        if !preg_match("/^[a-zA-Z0-9\\s]{2,11}$/", &from)?
            && !preg_match("/^(?:whatsapp:)?\\+[1-9]\\d{1,14}$/", &from)?
        {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
            )));
        }

        let endpoint = format!(
            "{}://{}/2010-04-01/Accounts/{}/Messages.json",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.account_sid
        );
        let options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        let mut body = array([
            ("From", Value::from(from.as_str())),
            ("To", Value::from(sms.get_phone())),
            ("Body", Value::from(sms.subject())),
        ]);
        let webhook_url = at(&options, "webhook_url");
        if !webhook_url.is_null() {
            body.insert("StatusCallback", webhook_url.clone());
        }
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "auth_basic",
                    auth_basic(&self.account_sid, &self.auth_token),
                ),
                ("body", Value::Array(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Twilio server.")?;

        if 201 != status_code {
            let error = to_array(&response)?;

            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: {} (see {}).",
                    text(at(&error, "message")),
                    text(at(&error, "more_info"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "sid")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(TwilioTransport);
