//! Port of Symfony\Component\Notifier\Bridge\Smsapi\SmsapiTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsapi-notifier SmsapiTransport.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, get, http_build_query, request, status_code, text,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.smsapi.pl";

/// `Symfony\Contracts\HttpClient\Exception\DecodingExceptionInterface`.
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `final class SmsapiTransport extends AbstractTransport`.
pub struct SmsapiTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: String,
    fast: AtomicBool,
    test: AtomicBool,
}

impl std::fmt::Debug for SmsapiTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsapiTransport")
            .field("from", &self.from)
            .field("fast", &self.fast)
            .field("test", &self.test)
            .finish_non_exhaustive()
    }
}

impl SmsapiTransport {
    /// `SmsapiTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Smsapi\\SmsapiTransport";

    /// `new SmsapiTransport($authToken, $from, $client, $dispatcher)`.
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
            fast: AtomicBool::new(false),
            test: AtomicBool::new(false),
        })
    }

    /// `setFast($fast)`.
    pub fn set_fast(&self, fast: bool) -> &Self {
        self.fast.store(fast, Ordering::Relaxed);
        self
    }

    /// `setTest($test)`.
    pub fn set_test(&self, test: bool) -> &Self {
        self.test.store(test, Ordering::Relaxed);
        self
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let query = array_filter(&array([
            ("from", Value::from(self.from.as_str())),
            (
                "fast",
                Value::Int(i64::from(self.fast.load(Ordering::Relaxed))),
            ),
            (
                "test",
                Value::Int(i64::from(self.test.load(Ordering::Relaxed))),
            ),
        ]));
        let query = if query.is_empty() {
            String::new()
        } else {
            format!("?{}", http_build_query(&query))
        };
        format!("smsapi://{}{query}", self.get_endpoint())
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

        // default request body
        let mut body = array([
            ("to", Value::from(sms.get_phone())),
            ("message", Value::from(sms.subject())),
            ("fast", Value::Bool(self.fast.load(Ordering::Relaxed))),
            ("format", Value::from("json")),
            ("encoding", Value::from("utf-8")),
            ("test", Value::Bool(self.test.load(Ordering::Relaxed))),
        ]);

        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.clone()
        } else {
            given
        };
        if !from.is_empty() {
            body.insert("from", Value::from(from.as_str()));
        }

        let endpoint = format!(
            "{}://{}/sms.do",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.auth_token.as_str())),
                ("body", Value::Array(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Smsapi server.")?;

        let content = match response.to_array(false) {
            Ok(content) => content,
            Err(error) if error.is_a(DECODING) => {
                return Err(
                    Error::http_transport("Could not decode body to an array.", &response)
                        .with_previous(Arc::new(error)),
                );
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if !at(&content, "error").is_null() || 200 != status_code {
            let reason = match at(&content, "message") {
                Value::Null => "unknown error".to_owned(),
                reason => text(reason),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS: \"{reason}\"."),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(get(at(&content, "list"), 0), "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmsapiTransport);
