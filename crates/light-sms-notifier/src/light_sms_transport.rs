//! Port of Symfony\Component\Notifier\Bridge\LightSms\LightSmsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/light-sms-notifier LightSmsTransport.php

use std::sync::Arc;

use md5::Digest as _;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, get, request, text};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "www.lightsms.com";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `self::ERROR_CODES[$errorCode] ?? self::ERROR_CODES[999]`.
fn error_message(code: i64) -> &'static str {
    match code {
        1 => "Missing Signature",
        2 => "Login not specified",
        3 => "Text not specified",
        4 => "Phone number not specified",
        5 => "Sender not specified",
        6 => "Invalid signature",
        7 => "Invalid login",
        8 => "Invalid sender name",
        9 => "Sender name not registered",
        10 => "Sender name not approved",
        11 => "There are forbidden words in the text",
        12 => "Error in SMS sending",
        13 => "Phone number is in the blackist. SMS sending to this number is forbidden.",
        14 => "There are more than 50 numbers in the request",
        15 => "List not specified",
        16 => "Invalid phone number",
        17 => "SMS ID not specified",
        18 => "Status not obtained",
        19 => "Empty response",
        20 => "The number already exists",
        21 => "No name",
        22 => "Template already exists",
        23 => "Missing Month (Format: YYYY-MM)",
        24 => "Timestamp not specified",
        25 => "Error in access to the list",
        26 => "There are no numbers in the list",
        27 => "No valid numbers",
        28 => "Missing start date (Format: YYYY-MM-DD)",
        29 => "Missing end date (Format: YYYY-MM-DD)",
        30 => "No date (format: YYYY-MM-DD)",
        31 => "Closing direction to the user",
        32 | 35 => "Not enough money",
        33 => "Missing phone number",
        34 => "Phone is in stop list",
        36 => "Cannot obtain information about phone",
        37 => "Base Id is not set",
        38 => "Phone number already exists in this database",
        39 => "Phone number does not exist in this database",
        _ => "Unknown Error",
    }
}

/// `final class LightSmsTransport extends AbstractTransport`.
pub struct LightSmsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    login: String,
    password: String,
    from: String,
}

impl std::fmt::Debug for LightSmsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LightSmsTransport")
            .field("login", &self.login)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl LightSmsTransport {
    /// `LightSmsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\LightSms\\LightSmsTransport";

    /// `new LightSmsTransport($login, $password, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        login: &str,
        password: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            login: login.to_owned(),
            password: password.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("lightsms://{}?from={}", self.get_endpoint(), self.from)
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

        let phone = escape_phone_number(&sms.get_phone());
        let from = sms.get_from();
        let sender = if from.is_empty() { &self.from } else { &from };
        // The keys in `ksort()` order.
        let mut data = array([
            ("login", Value::from(self.login.as_str())),
            ("phone", Value::from(phone.as_str())),
            ("sender", Value::from(sender.as_str())),
            ("text", Value::from(sms.subject())),
            (
                "timestamp",
                Value::Int(php2rs_compatibility_tools::value::clock::time()),
            ),
        ]);
        let signature = self.generate_signature(&data);
        data.insert("signature", Value::from(signature));

        let endpoint = format!(
            "{}://{}/external/get/send.php",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "GET",
            &endpoint,
            array([("query", Value::Array(data))]),
        )?;

        // The HTTP client's exception (its message has the URL, so the
        // login and the signature) is not kept as the previous exception.
        let unreachable =
            || Error::http_transport("Could not reach the remote LightSms server.", &response);
        let status_code = response.get_status_code().map_err(|_| unreachable())?;

        if 200 != status_code {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        }

        let content = match response.to_array(false) {
            Ok(content) => content,
            Err(error) if error.is_a(DECODING) => {
                return Err(Error::http_transport(
                    "Unable to send the SMS: Invalid response.",
                    &response,
                )
                .with_code(status_code));
            }
            Err(_) => return Err(unreachable()),
        };

        let by_phone = at(&content, &phone);
        let error_code = [
            at(&content, "error"),
            get(at(&content, ""), "error"),
            get(by_phone, "error"),
        ]
        .into_iter()
        .find(|value| !matches!(value, Value::Null))
        .map_or(-1, php2rs_compatibility_tools::value::ops::to_int);
        if 0 != error_code {
            if -1 == error_code {
                return Err(Error::http_transport("Unable to send the SMS.", &response));
            }

            return Err(Error::http_transport(
                format!("Unable to send the SMS: {}", error_message(error_code)),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let id = get(by_phone, "id_sms");
        if !matches!(id, Value::Null) {
            sent_message.set_message_id(&text(id));
        }

        Ok(sent_message)
    }

    /// `generateSignature($data)`: `md5()` of the values in key order and
    /// the password.
    fn generate_signature(&self, data: &PhpArray) -> String {
        let mut input: String = data.values().map(text).collect();
        input.push_str(&self.password);
        let digest = md5::Md5::digest(input.as_bytes());
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::bin2hex(&digest))
            .into_owned()
    }
}

/// `escapePhoneNumber($phoneNumber)`.
fn escape_phone_number(phone_number: &str) -> String {
    phone_number.replace('+', "00")
}

symfony_notifier::abstract_transport!(LightSmsTransport);
