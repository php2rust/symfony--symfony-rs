//! Port of Symfony\Component\Notifier\Bridge\Yunpian\YunpianTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/yunpian-notifier YunpianTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, request, text};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "sms.yunpian.com";

/// `class YunpianTransport extends AbstractTransport`.
pub struct YunpianTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
}

impl std::fmt::Debug for YunpianTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("YunpianTransport").finish_non_exhaustive()
    }
}

impl YunpianTransport {
    /// `YunpianTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Yunpian\\YunpianTransport";

    /// `new YunpianTransport($apiKey, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("yunpian://{}", self.get_endpoint())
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

        if !sms.get_from().is_empty() {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport does not support \"from\" in \"{}\".",
                Self::CLASS,
                SmsMessage::CLASS
            )));
        }

        let endpoint = format!(
            "{}://{}/v2/sms/single_send.json",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([(
                "body",
                Value::Array(array([
                    ("apikey", Value::from(self.api_key.as_str())),
                    ("mobile", Value::from(sms.get_phone())),
                    ("text", Value::from(sms.subject())),
                ])),
            )]),
        )?;

        // `catch (ExceptionInterface)`: any HTTP client exception, without
        // the previous one.
        let Ok(data) = response.to_array(false) else {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        };

        let code = at(&data, "code");
        if !code.is_null() && 0 != php2rs_compatibility_tools::value::ops::to_int(code) {
            let msg = match at(&data, "msg") {
                Value::Null => "Unknown reason".to_owned(),
                msg => text(msg),
            };
            return Err(Error::http_transport(
                format!(
                    "Unable to send SMS: \"Code: \"{}\". Message: \"{msg}\"\".",
                    text(code)
                ),
                &response,
            ));
        }

        let status_code = response
            .get_status_code()
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        if 300 <= status_code {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(YunpianTransport);
