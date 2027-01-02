//! Port of Symfony\Component\Notifier\Bridge\FortySixElks\FortySixElksTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/forty-six-elks-notifier FortySixElksTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, content, request, status_code, str_or, text, without_empty,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.46elks.com";

/// `final class FortySixElksTransport extends AbstractTransport`.
pub struct FortySixElksTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_username: String,
    api_password: String,
    from: String,
}

impl std::fmt::Debug for FortySixElksTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FortySixElksTransport")
            .field("api_username", &self.api_username)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl FortySixElksTransport {
    /// `FortySixElksTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FortySixElks\\FortySixElksTransport";

    /// `new FortySixElksTransport($apiUsername, $apiPassword, $from,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_username: &str,
        api_password: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_username: api_username.to_owned(),
            api_password: api_password.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "forty-six-elks://{}?from={}",
            self.get_endpoint(),
            self.from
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

        let options = array([
            (
                "from",
                str_or(&sms.get_from(), Value::from(self.from.as_str())),
            ),
            ("to", Value::from(sms.get_phone())),
            ("message", Value::from(sms.subject())),
        ]);

        let endpoint = format!(
            "{}://{}/a1/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "auth_basic",
                    auth_basic(&self.api_username, &self.api_password),
                ),
                ("body", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote 46elks server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Unable to post the 46elks message: {}", content(&response)?),
                &response,
            ));
        }

        let result = response
            .to_array(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&match at(&result, "id") {
            Value::Null => String::new(),
            id => text(id),
        });

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(FortySixElksTransport);
