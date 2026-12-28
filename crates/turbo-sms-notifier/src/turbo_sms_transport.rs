//! Port of Symfony\Component\Notifier\Bridge\TurboSms\TurboSmsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/turbo-sms-notifier TurboSmsTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::exception::Class;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, preg_match, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.turbosms.ua";

/// `SUBJECT_LATIN_LIMIT`.
const SUBJECT_LATIN_LIMIT: usize = 1521;
/// `SUBJECT_CYRILLIC_LIMIT`.
const SUBJECT_CYRILLIC_LIMIT: usize = 661;
/// `SENDER_LIMIT`.
const SENDER_LIMIT: usize = 20;

/// `final class TurboSmsTransport extends AbstractTransport`; see
/// <https://turbosms.ua/api.html>.
pub struct TurboSmsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for TurboSmsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurboSmsTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

/// `assertValidFrom($from)`.
fn assert_valid_from(from: &str) -> Result<()> {
    if from.chars().count() > SENDER_LIMIT {
        return Err(Error::new(
            Class::Length,
            format!(
                "The sender length of a TurboSMS message must not exceed {SENDER_LIMIT} characters."
            ),
        ));
    }
    Ok(())
}

/// `assertValidSubject($subject)`.
fn assert_valid_subject(subject: &str) -> Result<()> {
    // Detect if there is at least one cyrillic symbol in the text
    let (subject_limit, symbols) = if preg_match("/\\p{Cyrillic}/u", subject)? {
        (SUBJECT_CYRILLIC_LIMIT, "cyrillic")
    } else {
        (SUBJECT_LATIN_LIMIT, "latin")
    };

    if subject.chars().count() > subject_limit {
        return Err(Error::new(
            Class::Length,
            format!(
                "The subject length for \"{symbols}\" symbols of a TurboSMS message must not exceed {subject_limit} characters."
            ),
        ));
    }
    Ok(())
}

/// The error of a reply: its `response_code` and `response_status`.
fn reply_error(result: &Value, response: &symfony_http_client::Response) -> Error {
    Error::http_transport(
        format!(
            "Unable to send SMS with TurboSMS: Error code {} with message \"{}\".",
            php2rs_compatibility_tools::value::ops::to_int(get(result, "response_code")),
            text(get(result, "response_status"))
        ),
        response,
    )
}

impl TurboSmsTransport {
    /// `TurboSmsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\TurboSms\\TurboSmsTransport";

    /// `new TurboSmsTransport($authToken, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// A `LengthException` when the sender is longer than 20 characters;
    /// what `HttpClient::create()` throws when no client is given.
    pub fn new(
        auth_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        assert_valid_from(from)?;

        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "turbosms://{}?from={}",
            self.get_endpoint(),
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::urlencode(
                self.from.as_bytes()
            ))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        assert_valid_subject(&sms.subject())?;

        let from_message = sms.get_from();
        let from = if from_message.is_empty() || from_message == "0" {
            self.from.clone()
        } else {
            assert_valid_from(&from_message)?;
            from_message
        };

        let endpoint = format!(
            "{}://{}/message/send.json",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.auth_token.as_str())),
                (
                    "json",
                    Value::Array(array([(
                        "sms",
                        Value::Array(array([
                            ("sender", Value::from(from.as_str())),
                            (
                                "recipients",
                                Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
                            ),
                            ("text", Value::from(sms.subject())),
                        ])),
                    )])),
                ),
            ]),
        )?;

        if 200 == status_code(&response, "Could not reach the remote TurboSMS server.")? {
            let success = to_array(&response)?;

            let response_result = get(at(&success, "response_result"), 0);
            let message_id = get(response_result, "message_id");
            if message_id.is_null() {
                return Err(reply_error(response_result, &response));
            }

            let sent_message =
                SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
            sent_message.set_message_id(&text(message_id));

            return Ok(sent_message);
        }

        let error = Value::Array(to_array(&response)?);

        Err(reply_error(&error, &response))
    }
}

symfony_notifier::abstract_transport!(TurboSmsTransport);
