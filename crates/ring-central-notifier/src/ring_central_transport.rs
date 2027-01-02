//! Port of Symfony\Component\Notifier\Bridge\RingCentral\RingCentralTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ring-central-notifier RingCentralTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, preg_match, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::RingCentralOptions;

const HOST: &str = "platform.ringcentral.com";

/// `final class RingCentralTransport extends AbstractTransport`.
pub struct RingCentralTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_token: String,
    from: String,
}

impl std::fmt::Debug for RingCentralTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RingCentralTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

/// `$array[$key]` as an array (a new one when it is not one).
fn sub_array(array: &PhpArray, key: &str) -> PhpArray {
    match at(array, key) {
        Value::Array(sub) => sub.clone(),
        _ => PhpArray::new(),
    }
}

impl RingCentralTransport {
    /// `RingCentralTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\RingCentral\\RingCentralTransport";

    /// `new RingCentralTransport($apiToken, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_token: api_token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("ringcentral://{}?from={}", self.get_endpoint(), self.from)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, RingCentralOptions>(message)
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
        options.insert("text", Value::from(sms.subject()));
        let given = sms.get_from();
        let from_number = if given.is_empty() {
            self.from.clone()
        } else {
            given
        };
        let mut from = sub_array(&options, "from");
        from.insert("phoneNumber", Value::from(from_number.as_str()));
        options.insert("from", Value::Array(from));
        let mut to = sub_array(&options, "to");
        // A list of recipients has a free next index.
        let _ = to.push(Value::Array(array([(
            "phoneNumber",
            Value::from(sms.get_phone()),
        )])));
        options.insert("to", Value::Array(to));

        if !preg_match("/^\\+[1-9]\\d{1,14}$/", &from_number)? {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{from_number}\" is not a valid phone number. Phone number must be in E.164 format."
            )));
        }

        let endpoint = format!(
            "{}://{}/restapi/v1.0/account/~/extension/~/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.api_token.as_str())),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code =
            status_code(&response, "Could not reach the remote Ring Central server.")?;

        if 200 != status_code {
            let error = to_array(&response)?;
            let reason = ["message", "error_description", "description"]
                .into_iter()
                .map(|key| at(&error, key))
                .find(|value| !value.is_null())
                .map_or_else(|| "unknown failure".to_owned(), text);
            return Err(Error::http_transport(
                format!("Unable to send the SMS - \"{reason}\"."),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(RingCentralTransport);
