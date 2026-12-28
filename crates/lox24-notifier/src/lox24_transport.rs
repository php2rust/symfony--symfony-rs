//! Port of Symfony\Component\Notifier\Bridge\Lox24\Lox24Transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lox24-notifier Lox24Transport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, http_build_query, preg_match, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::{Lox24Options, Type, VoiceLanguage};

const HOST: &str = "api.lox24.eu";

/// `final class Lox24Transport extends AbstractTransport`.
pub struct Lox24Transport {
    base: AbstractTransport,
    client: SharedHttpClient,
    user: String,
    token: String,
    from: String,
    options: PhpArray,
}

impl std::fmt::Debug for Lox24Transport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lox24Transport")
            .field("user", &self.user)
            .field("from", &self.from)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl Lox24Transport {
    /// `Lox24Transport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Lox24Transport";

    /// `new Lox24Transport($user, $token, $from, $options, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        user: &str,
        token: &str,
        from: &str,
        options: PhpArray,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            user: user.to_owned(),
            token: token.to_owned(),
            from: from.to_owned(),
            options,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        // `['from' => $this->from, ...$this->options]`.
        let mut params = PhpArray::new();
        params.insert("from", Value::from(self.from.as_str()));
        for (key, value) in self.options.iter() {
            if let Key::Str(_) = key {
                params.insert(key.clone(), value.clone());
            } else {
                // A full array (PHP's "next element is already occupied")
                // cannot happen with the two or more free slots here.
                let _ = params.push(value.clone());
            }
        }

        let query = if params.is_empty() {
            String::new()
        } else {
            format!("?{}", http_build_query(&params))
        };

        format!("lox24://{}{query}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, Lox24Options>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let sms = match message.downcast_ref::<SmsMessage>() {
            Some(sms) if Self::supports_message(message.as_ref()) => sms,
            _ => {
                return Err(Error::unsupported_message_type(
                    Self::CLASS,
                    SmsMessage::CLASS,
                    message.class(),
                ));
            }
        };

        let message_from = sms.get_from();
        let from = if message_from.is_empty() {
            self.from.clone()
        } else {
            message_from
        };

        if !Self::is_from_valid(&from)? {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
            )));
        }

        let mut body = array([
            ("sender_id", Value::from(from.as_str())),
            ("phone", Value::from(sms.get_phone())),
            ("text", Value::from(sms.subject())),
        ]);

        let options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        Self::set_is_text_deleted(&mut body, &options);
        Self::set_callback_data(&mut body, &options);
        Self::set_delivery_at(&mut body, &options);
        Self::set_service_code(&mut body, &options)?;
        Self::set_voice_lang(&mut body, &options)?;

        let response = request(
            &self.client,
            "POST",
            &format!("{}://{}/sms", self.base.http_scheme(), self.get_endpoint()),
            array([
                (
                    "headers",
                    Value::Array(array([
                        (
                            "X-LOX24-AUTH-TOKEN",
                            Value::from(format!("{}:{}", self.user, self.token)),
                        ),
                        ("Accept", Value::from("application/json")),
                        ("Content-Type", Value::from("application/json")),
                        ("User-Agent", Value::from("LOX24 Symfony Notifier")),
                    ])),
                ),
                ("json", Value::Array(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote LOX24 server.")?;

        if 201 != status_code {
            let error = to_array(&response)?;

            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\".",
                    text(at(&error, "detail"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "uuid")));

        Ok(sent_message)
    }

    /// `isFromValid($from)`.
    fn is_from_valid(from: &str) -> Result<bool> {
        Ok(preg_match("/^[.\\-a-zA-Z0-9_ ]{2,11}$/", from)?
            || preg_match("/^\\+[1-9]\\d{1,14}$/", from)?)
    }

    /// `setIsTextDeleted($body, $options)`.
    fn set_is_text_deleted(body: &mut PhpArray, options: &PhpArray) {
        body.insert(
            "is_text_deleted",
            Value::Bool(at(options, "delete_text").is_truthy()),
        );
    }

    /// `setCallbackData($body, $options)`.
    fn set_callback_data(body: &mut PhpArray, options: &PhpArray) {
        let callback_data = at(options, "callback_data");
        if callback_data.is_truthy() {
            body.insert("callback_data", callback_data.clone());
        }
    }

    /// `setDeliveryAt($body, $options)`.
    fn set_delivery_at(body: &mut PhpArray, options: &PhpArray) {
        let delivery_at =
            php2rs_compatibility_tools::value::ops::to_int(at(options, "delivery_at"));
        body.insert("delivery_at", Value::Int(delivery_at.max(0)));
    }

    /// `setServiceCode($body, $options)`.
    fn set_service_code(body: &mut PhpArray, options: &PhpArray) -> Result<()> {
        let code = match at(options, "type") {
            Value::Null => Type::Sms.value().to_owned(),
            code => text(code),
        };

        let Some(r#type) = Type::try_from(&code) else {
            return Err(Error::invalid_argument(format!(
                "Invalid type: \"{code}\"."
            )));
        };

        body.insert("service_code", Value::from(r#type.get_service_code()));
        Ok(())
    }

    /// `setVoiceLang($body, $options)`.
    fn set_voice_lang(body: &mut PhpArray, options: &PhpArray) -> Result<()> {
        let voice_lang = at(options, "voice_lang");
        if voice_lang.is_truthy() {
            let voice_lang = text(voice_lang).to_ascii_uppercase();
            let Some(lang) = VoiceLanguage::try_from(&voice_lang) else {
                let allowed = VoiceLanguage::CASES
                    .iter()
                    .map(|case| case.value())
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(Error::invalid_argument(format!(
                    "The \"voice_lang\" option \"{voice_lang}\" is not a valid language. Allowed languages are: {allowed}."
                )));
            };

            if VoiceLanguage::Auto != lang {
                body.insert("voice_lang", Value::from(lang.value()));
            }
        }
        Ok(())
    }
}

symfony_notifier::abstract_transport!(Lox24Transport);
