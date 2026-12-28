//! Port of Symfony\Component\Notifier\Bridge\SmsProxima\SmsProximaTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-proxima-notifier SmsProximaTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage, SmsMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, request, status_code, str_or, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::SmsProximaOptions;

const HOST: &str = "sms-proxima.com";

/// `final class SmsProximaTransport extends AbstractTransport`.
pub struct SmsProximaTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    from: String,
}

impl std::fmt::Debug for SmsProximaTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsProximaTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmsProximaTransport {
    /// `SmsProximaTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SmsProxima\\SmsProximaTransport";

    /// `new SmsProximaTransport($token, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "sms-proxima://{}?from={}",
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

        let mut body = array([
            ("to", Value::from(sms.get_phone())),
            (
                "sender",
                str_or(&sms.get_from(), Value::from(self.from.as_str())),
            ),
            ("message", Value::from(sms.subject())),
            ("stop", Value::Int(1)),
        ]);
        let mut headers = array([
            (
                "Authorization",
                Value::from(format!("Bearer {}", self.token)),
            ),
            ("Content-Type", Value::from("application/json")),
            ("Accept", Value::from("application/json")),
        ]);

        let options = message.options();
        if let Some(options) = options
            .as_deref()
            .and_then(|options| (options as &dyn Any).downcast_ref::<SmsProximaOptions>())
        {
            let options = options.to_array();
            for key in ["stop", "sandbox", "timeToSend"] {
                let value = at(&options, key);
                if !value.is_null() {
                    body.insert(key, value.clone());
                }
            }
            let idempotency_key = at(&options, "idempotencyKey");
            if !idempotency_key.is_null() {
                headers.insert("Idempotency-Key", idempotency_key.clone());
            }
        }

        let endpoint = format!(
            "{}://{}/api/sms/send",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("headers", Value::Array(headers)),
                ("json", Value::Array(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote SMS Proxima server.")?;
        let response_data = to_array(&response)?;

        if 200 != status_code {
            let message = match at(&response_data, "message") {
                Value::Null => "Unknown error".to_owned(),
                message => text(message),
            };
            let code = match at(&response_data, "code") {
                Value::Null => status_code.to_string(),
                code => text(code),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS: \"{message}\" ({code})."),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&response_data, "ticket")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmsProximaTransport);
