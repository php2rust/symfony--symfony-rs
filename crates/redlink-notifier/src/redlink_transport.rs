//! Port of Symfony\Component\Notifier\Bridge\Redlink\RedlinkTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redlink-notifier RedlinkTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, get, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::RedlinkOptions;

const HOST: &str = "api.redlink.pl";

/// `final class RedlinkTransport extends AbstractTransport`.
pub struct RedlinkTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_token: String,
    app_token: String,
    from: Option<String>,
    version: Option<String>,
}

impl std::fmt::Debug for RedlinkTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedlinkTransport")
            .field("from", &self.from)
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

impl RedlinkTransport {
    /// `RedlinkTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Redlink\\RedlinkTransport";

    /// `new RedlinkTransport($apiToken, $appToken, $from, $version,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    #[expect(
        clippy::similar_names,
        reason = "upstream's parameter names: apiToken and appToken"
    )]
    pub fn new(
        api_token: &str,
        app_token: &str,
        from: Option<&str>,
        version: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_token: api_token.to_owned(),
            app_token: app_token.to_owned(),
            from: from.map(str::to_owned),
            version: version.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "redlink://{}?from={}&version={}",
            self.get_endpoint(),
            self.from.as_deref().unwrap_or_default(),
            self.version.as_deref().unwrap_or_default()
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, RedlinkOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());

        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.as_deref().map_or(Value::Null, Value::from)
        } else {
            Value::from(given)
        };

        let endpoint = format!(
            "{}://{}/{}/sms",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.version.as_deref().unwrap_or_default()
        );

        // array_merge(): the option keys are strings.
        let mut body = array([
            ("sender", from),
            ("message", Value::from(sms.subject())),
            (
                "phoneNumbers",
                Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
            ),
        ]);
        for (key, value) in array_filter(&options).iter() {
            body.insert(key.clone(), value.clone());
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("Authorization", Value::from(self.api_token.as_str())),
                        ("Application-Key", Value::from(self.app_token.as_str())),
                    ])),
                ),
                ("json", Value::Array(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Redlink server.")?;

        let content = to_array(&response)?;

        if 200 != status_code {
            let request_unique_identifier = text(get(at(&content, "meta"), "uniqId"));

            let error_message = text(get(get(at(&content, "errors"), 0), "message"));

            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{error_message}\". UniqId: ({request_unique_identifier})."
                ),
                &response,
            ));
        }

        let message_id = text(get(get(at(&content, "data"), 0), "externalId"));

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());

        sent_message.set_message_id(&message_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(RedlinkTransport);
