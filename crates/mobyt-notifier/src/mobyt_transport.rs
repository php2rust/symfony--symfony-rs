//! Port of Symfony\Component\Notifier\Bridge\Mobyt\MobytTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mobyt-notifier MobytTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::MobytOptions;

const HOST: &str = "app.mobyt.fr";

/// `final class MobytTransport extends AbstractTransport`.
pub struct MobytTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    account_sid: String,
    auth_token: String,
    from: String,
    type_quality: String,
}

impl std::fmt::Debug for MobytTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MobytTransport")
            .field("from", &self.from)
            .field("type_quality", &self.type_quality)
            .finish_non_exhaustive()
    }
}

impl MobytTransport {
    /// `MobytTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Mobyt\\MobytTransport";

    /// `new MobytTransport($accountSid, $authToken, $from, $typeQuality,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unsupported type quality; what
    /// `HttpClient::create()` throws when no client is given.
    pub fn new(
        account_sid: &str,
        auth_token: &str,
        from: &str,
        type_quality: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        let type_quality = MobytOptions::validate_message_type(
            type_quality.unwrap_or(MobytOptions::MESSAGE_TYPE_QUALITY_LOW),
        )?;

        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            account_sid: account_sid.to_owned(),
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
            type_quality,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "mobyt://{}?from={}&type_quality={}",
            self.get_endpoint(),
            self.from,
            self.type_quality
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, MobytOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        if options
            .get(&Key::from("message_type"))
            .is_none_or(Value::is_null)
        {
            options.insert("message_type", Value::from(self.type_quality.as_str()));
        }
        options.insert("message", Value::from(sms.subject()));
        options.insert(
            "recipient",
            Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
        );
        let from = sms.get_from();
        let sender = if from.is_empty() {
            self.from.clone()
        } else {
            from
        };
        options.insert("sender", Value::from(sender));

        let endpoint = format!(
            "{}://{}/API/v1.0/REST/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("user_key", Value::from(self.account_sid.as_str())),
                        ("Access_token", Value::from(self.auth_token.as_str())),
                    ])),
                ),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Mobyt server.")?;

        if 401 == status_code || 404 == status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\". Check your credentials.",
                    sms.subject()
                ),
                &response,
            ));
        }

        if 201 != status_code {
            let error = to_array(&response)?;

            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\".",
                    text(at(&error, "result"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "order_id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(MobytTransport);
