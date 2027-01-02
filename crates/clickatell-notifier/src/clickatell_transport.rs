//! Port of Symfony\Component\Notifier\Bridge\Clickatell\ClickatellTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/clickatell-notifier ClickatellTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, nullable, request, status_code, str_or, text, to_array, without_empty,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.clickatell.com";

/// `final class ClickatellTransport extends AbstractTransport`.
pub struct ClickatellTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: Option<String>,
}

impl std::fmt::Debug for ClickatellTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClickatellTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl ClickatellTransport {
    /// `ClickatellTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Clickatell\\ClickatellTransport";

    /// `new ClickatellTransport($authToken, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        auth_token: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            auth_token: auth_token.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        match &self.from {
            None => format!("clickatell://{}", self.get_endpoint()),
            Some(from) => format!("clickatell://{}?from={from}", self.get_endpoint()),
        }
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
            "{}://{}/rest/message",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let options = array([
            (
                "from",
                str_or(&sms.get_from(), nullable(self.from.as_deref())),
            ),
            (
                "to",
                Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
            ),
            ("text", Value::from(sms.subject())),
        ]);

        let headers = array([
            ("Accept", Value::from("application/json")),
            (
                "Authorization",
                Value::from(format!("Bearer {}", self.auth_token)),
            ),
            ("Content-Type", Value::from("application/json")),
            ("X-Version", Value::from(1)),
        ]);
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("headers", Value::Array(headers)),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Clickatell server.")?;

        if 202 == status_code {
            let result = response
                .to_array(true)
                .map_err(|error| Error::from_throwable(Box::new(error)))?;
            let sent_message =
                SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
            let id = get(get(get(at(&result, "data"), "message"), 0), "apiMessageId");
            sent_message.set_message_id(&text(id));
            return Ok(sent_message);
        }

        let content = to_array(&response)?;
        let error = at(&content, "error");
        let error_code = php2rs_compatibility_tools::value::ops::to_int(get(error, "code"));
        let error_info = text(get(error, "description"));
        let error_documentation = text(get(error, "documentation"));
        Err(Error::http_transport(
            format!(
                "Unable to send SMS with Clickatell: Error code {error_code} with message \"{error_info}\" ({error_documentation})."
            ),
            &response,
        ))
    }
}

symfony_notifier::abstract_transport!(ClickatellTransport);
