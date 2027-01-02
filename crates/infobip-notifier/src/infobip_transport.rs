//! Port of Symfony\Component\Notifier\Bridge\Infobip\InfobipTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/infobip-notifier InfobipTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, str_or, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

/// `final class InfobipTransport extends AbstractTransport`.
pub struct InfobipTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for InfobipTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InfobipTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl InfobipTransport {
    /// `InfobipTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Infobip\\InfobipTransport";

    /// `new InfobipTransport($authToken, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        auth_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
        })
    }

    /// `getEndpoint()`: the host (no default host) and the port.
    fn get_endpoint(&self) -> String {
        let (host, port) = self.base.host_and_port();
        let host = host.unwrap_or_default();
        match port.filter(|port| *port != 0) {
            Some(port) => format!("{host}:{port}"),
            None => host,
        }
    }

    fn dsn_string(&self) -> String {
        format!("infobip://{}?from={}", self.get_endpoint(), self.from)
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

        let endpoint = format!(
            "{}://{}/sms/2/text/advanced",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let destination = Value::Array(array([("to", Value::from(sms.get_phone()))]));
        let sms_message = Value::Array(array([
            (
                "from",
                str_or(&sms.get_from(), Value::from(self.from.as_str())),
            ),
            ("destinations", Value::Array(PhpArray::list([destination]))),
            ("text", Value::from(sms.subject())),
        ]));
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([(
                        "Authorization",
                        Value::from(format!("App {}", self.auth_token)),
                    )])),
                ),
                (
                    "json",
                    Value::Array(array([(
                        "messages",
                        Value::Array(PhpArray::list([sms_message])),
                    )])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Infobip server.")?;

        if 200 != status_code {
            let content = to_array(&response)?;
            let exception = get(at(&content, "requestError"), "serviceException");
            let or_empty = |value: &Value| match value {
                Value::Null => String::new(),
                value => text(value),
            };
            let error_message = or_empty(get(exception, "messageId"));
            let error_info = or_empty(get(exception, "text"));
            return Err(Error::http_transport(
                format!("Unable to send the SMS: {error_message} ({error_info})."),
                &response,
            ));
        }

        let result = to_array(&response)?;
        let status = get(get(at(&result, "messages"), 0), "status");
        if Value::from("REJECTED").identical(get(status, "groupName")) {
            let name = match get(status, "name") {
                Value::Null => "REJECTED".to_owned(),
                name => text(name),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS: {name}"),
                &response,
            ));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(InfobipTransport);
