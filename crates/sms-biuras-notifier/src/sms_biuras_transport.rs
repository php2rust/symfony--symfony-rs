//! Port of Symfony\Component\Notifier\Bridge\SmsBiuras\SmsBiurasTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-biuras-notifier SmsBiurasTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, request};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "savitarna.smsbiuras.lt";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `self::ERROR_CODES`.
const ERROR_CODES: [(i64, &str); 11] = [
    (
        1,
        "The message was processed and sent to the mobile operator. But delivery confirmations have not yet been returned.",
    ),
    (2, "SMS not delivered."),
    (
        3,
        "The SMS message was successfully delivered to the recipient.",
    ),
    (
        4,
        "The message was sent and expired because it could not be delivered to the recipient during its validity period (48 hours according to our default platform).",
    ),
    (
        5,
        "The message was received but the operator returned \"Rejected\" as the final status.",
    ),
    (
        6,
        "Missing parameters, check that you are using all required parameters.",
    ),
    (7, " Wrong apikey or uid."),
    (
        8,
        "Sender ID - \"from\". Must be approved by an administrator.",
    ),
    (9, "Balance insufficient, please top up the account."),
    (
        10,
        "Bad date format for schedule parameter. Ex: urlencode(\"2021-03-11 12:00\").",
    ),
    (999, "Unknown Error"),
];

/// `getErrorMsg($errorCode)`.
fn get_error_msg(error_code: i64) -> &'static str {
    let find = |code: i64| {
        ERROR_CODES
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, message)| *message)
    };
    find(error_code).or_else(|| find(999)).unwrap_or_default()
}

/// `preg_match($pattern, $subject, $matches)`: `$matches[1]` on a match.
fn first_group(pattern: &str, subject: &str) -> Result<Option<String>> {
    let regex = Pcre::new(pattern.as_bytes()).map_err(|e| Error::logic(e.to_string()))?;
    let groups = regex.captures_from(subject.as_bytes(), 0).unwrap_or(None);
    Ok(groups.map(|groups| {
        groups
            .get(1)
            .copied()
            .flatten()
            .and_then(|(start, end)| subject.get(start..end))
            .unwrap_or_default()
            .to_owned()
    }))
}

/// `final class SmsBiurasTransport extends AbstractTransport`.
pub struct SmsBiurasTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    uid: String,
    api_key: String,
    from: String,
    test_mode: bool,
}

impl std::fmt::Debug for SmsBiurasTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsBiurasTransport")
            .field("uid", &self.uid)
            .field("from", &self.from)
            .field("test_mode", &self.test_mode)
            .finish_non_exhaustive()
    }
}

impl SmsBiurasTransport {
    /// `SmsBiurasTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SmsBiuras\\SmsBiurasTransport";

    /// `new SmsBiurasTransport($uid, $apiKey, $from, $testMode, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        uid: &str,
        api_key: &str,
        from: &str,
        test_mode: bool,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            uid: uid.to_owned(),
            api_key: api_key.to_owned(),
            from: from.to_owned(),
            test_mode,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "smsbiuras://{}?from={}{}",
            self.get_endpoint(),
            self.from,
            if self.test_mode { "&test_mode=1" } else { "" }
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
    }

    /// The transport error for a failure that must not show the request
    /// URL (it holds the API key): no previous exception.
    fn unreachable(
        error: &symfony_http_client::Exception,
        response: &symfony_http_client::Response,
    ) -> Error {
        if error.is_a(TRANSPORT) {
            Error::http_transport("Could not reach the remote SmsBiuras server.", response)
        } else {
            Error::from_throwable(Box::new(error.clone()))
        }
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let endpoint = format!("{}://{}/api?", self.base.http_scheme(), self.get_endpoint());
        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.clone()
        } else {
            given
        };
        let response = request(
            &self.client,
            "GET",
            &endpoint,
            array([(
                "query",
                Value::Array(array([
                    ("uid", Value::from(self.uid.as_str())),
                    ("apikey", Value::from(self.api_key.as_str())),
                    ("message", Value::from(sms.subject())),
                    ("from", Value::from(from.as_str())),
                    ("test", Value::Int(i64::from(self.test_mode))),
                    ("to", Value::from(sms.get_phone())),
                ])),
            )]),
        )?;

        let status_code = response
            .get_status_code()
            .map_err(|error| Self::unreachable(&error, &response))?;

        if 200 != status_code {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        }

        let content = response
            .get_content(true)
            .map_err(|error| Self::unreachable(&error, &response))?
            .to_string_lossy()
            .into_owned();

        if let Some(code) = first_group("/^ERROR: (\\d+)$/", &content)? {
            let code = code.parse::<i64>().unwrap_or(999);
            return Err(Error::http_transport(
                format!("Unable to send the SMS: {}", get_error_msg(code)),
                &response,
            ));
        }

        if let Some(id) = first_group("/^OK: (\\d+)$/", &content)? {
            let sent_message =
                SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
            sent_message.set_message_id(&id);
            return Ok(sent_message);
        }

        Err(Error::http_transport("Unable to send the SMS.", &response))
    }
}

symfony_notifier::abstract_transport!(SmsBiurasTransport);
