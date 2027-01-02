//! Port of Symfony\Component\Notifier\Bridge\Primotexto\PrimotextoTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/primotexto-notifier PrimotextoTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::{PrimotextoErrorCode, PrimotextoOptions};

const HOST: &str = "api.primotexto.com";

/// `final class PrimotextoTransport extends AbstractTransport`.
pub struct PrimotextoTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    from: Option<String>,
}

impl std::fmt::Debug for PrimotextoTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrimotextoTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl PrimotextoTransport {
    /// `PrimotextoTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Primotexto\\PrimotextoTransport";

    /// `new PrimotextoTransport($apiKey, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "primotexto://{}{}",
            self.get_endpoint(),
            self.from
                .as_deref()
                .map_or_else(String::new, |from| format!("?from={from}"))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, PrimotextoOptions>(message)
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
        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.as_deref().map_or(Value::Null, Value::from)
        } else {
            Value::from(given)
        };
        options.insert("from", from);
        options.insert("number", Value::from(sms.get_phone()));
        options.insert("message", Value::from(sms.subject()));

        let endpoint = format!(
            "{}://{}/v2/notification/messages/send",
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
                        ("X-Primotexto-ApiKey", Value::from(self.api_key.as_str())),
                        ("Content-Type", Value::from("application/json")),
                    ])),
                ),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Primotexto server.")?;

        if 200 != status_code {
            let error = to_array(&response)?;
            let code = at(&error, "code");
            let error_code_value =
                PrimotextoErrorCode::try_from(php2rs_compatibility_tools::value::ops::to_int(code))
                    .unwrap_or(PrimotextoErrorCode::UnknownError);

            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS, error \"{}\" : \"{}\".",
                    text(code),
                    error_code_value.name()
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "snapshotId")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(PrimotextoTransport);
