//! Port of Symfony\Component\Notifier\Bridge\Unifonic\UnifonicTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/unifonic-notifier UnifonicTransport.php

use std::cmp::Ordering;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, request, text, to_array};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "el.cloud.unifonic.com";

/// `final class UnifonicTransport extends AbstractTransport`.
pub struct UnifonicTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    app_sid: String,
    from: Option<String>,
}

impl std::fmt::Debug for UnifonicTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnifonicTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl UnifonicTransport {
    /// `UnifonicTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Unifonic\\UnifonicTransport";

    /// `new UnifonicTransport($appSid, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        app_sid: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            app_sid: app_sid.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "unifonic://{}{}",
            self.get_endpoint(),
            self.from
                .as_ref()
                .map_or_else(String::new, |from| format!("?from={from}"))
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

        let endpoint = format!(
            "{}://{}/rest/SMS/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let mut body = array([
            ("AppSid", Value::from(self.app_sid.as_str())),
            ("Body", Value::from(sms.subject())),
            ("Recipient", Value::from(sms.get_phone())),
        ]);

        let from = sms.get_from();
        if !from.is_empty() {
            body.insert("SenderID", Value::from(from.as_str()));
        } else if let Some(from) = &self.from {
            body.insert("SenderID", Value::from(from.as_str()));
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("body", Value::Array(body))]),
        )?;

        let status_code = response.get_status_code().map_err(|error| {
            Error::http_transport(
                format!("Could not reach \"{endpoint}\" endpoint."),
                &response,
            )
            .with_previous(Arc::new(error))
        })?;

        if 200 != status_code {
            return Err(Error::http_transport("Unable to send SMS.", &response));
        }

        let content = to_array(&response)?;

        if php2rs_compatibility_tools::value::ops::compare(
            &Value::from("true"),
            at(&content, "success"),
        ) != Ordering::Equal
        {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS. Reason: \"{}\". Error code: \"{}\".",
                    text(at(&content, "message")),
                    text(at(&content, "errorCode"))
                ),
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

symfony_notifier::abstract_transport!(UnifonicTransport);
