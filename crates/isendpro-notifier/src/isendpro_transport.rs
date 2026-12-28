//! Port of Symfony\Component\Notifier\Bridge\Isendpro\IsendproTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/isendpro-notifier IsendproTransport.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, get, random_hex, request, text};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "apirest.isendpro.com";

/// `Symfony\Contracts\HttpClient\Exception\DecodingExceptionInterface`.
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class IsendproTransport extends AbstractTransport`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's constructor arguments $noStop and $sandbox"
)]
pub struct IsendproTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    keyid: String,
    from: Option<String>,
    no_stop: bool,
    sandbox: bool,
}

impl std::fmt::Debug for IsendproTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IsendproTransport")
            .field("from", &self.from)
            .field("no_stop", &self.no_stop)
            .field("sandbox", &self.sandbox)
            .finish_non_exhaustive()
    }
}

impl IsendproTransport {
    /// `IsendproTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Isendpro\\IsendproTransport";

    /// `new IsendproTransport($keyid, $from, $noStop, $sandbox, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's constructor arguments $noStop and $sandbox"
    )]
    pub fn new(
        keyid: &str,
        from: Option<&str>,
        no_stop: bool,
        sandbox: bool,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            keyid: keyid.to_owned(),
            from: from.map(str::to_owned),
            no_stop,
            sandbox,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let (no_stop, sandbox) = (i64::from(self.no_stop), i64::from(self.sandbox));
        match &self.from {
            None => format!(
                "isendpro://{}?no_stop={no_stop}&sandbox={sandbox}",
                self.get_endpoint()
            ),
            Some(from) => format!(
                "isendpro://{}?from={from}&no_stop={no_stop}&sandbox={sandbox}",
                self.get_endpoint()
            ),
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

        let message_id = random_hex(7)?;
        let mut message_data = array([
            ("keyid", Value::from(self.keyid.as_str())),
            ("num", Value::from(sms.get_phone())),
            ("sms", Value::from(sms.subject())),
            ("sandbox", Value::from(i64::from(self.sandbox))),
            ("tracker", Value::from(message_id.as_str())),
        ]);
        if self.no_stop {
            message_data.insert("nostop", Value::from("1"));
        }
        let from = sms.get_from();
        if !from.is_empty() {
            message_data.insert("emetteur", Value::from(from));
        } else if let Some(from) = &self.from {
            message_data.insert("emetteur", Value::from(from.as_str()));
        }

        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/cgi-bin/sms",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("Accept", Value::from("application/json")),
                        ("Cache-Control", Value::from("no-cache")),
                    ])),
                ),
                ("json", Value::Array(message_data)),
            ]),
        )?;

        let unreachable = |error: symfony_http_client::Exception| {
            Error::http_transport("Could not reach the remote iSendPro server.", &response)
                .with_previous(Arc::new(error))
        };
        let status_code = response.get_status_code().map_err(unreachable)?;

        let error_message = match response.to_array(false) {
            Ok(result) => {
                let details = get(get(at(&result, "etat"), "etat"), 0);
                let details_code = match get(details, "code") {
                    Value::Null => -1,
                    code => php2rs_compatibility_tools::value::ops::to_int(code),
                };
                if 200 == status_code && 0 == details_code {
                    let sent_message =
                        SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
                    sent_message.set_message_id(&message_id);
                    return Ok(sent_message);
                }

                let mut error_message = format!("Unable to send the SMS: error {status_code}.");
                let details_message = get(details, "message");
                if details_message.is_truthy() {
                    let _ = write!(
                        error_message,
                        " Details from iSendPro: {details_code}: \"{}\".",
                        text(details_message)
                    );
                }
                error_message
            }
            Err(error) if error.is_a(TRANSPORT) => return Err(unreachable(error)),
            Err(error) if error.is_a(DECODING) => {
                format!("Unable to send the SMS: error {status_code}. {error}")
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        Err(Error::http_transport(error_message, &response))
    }
}

symfony_notifier::abstract_transport!(IsendproTransport);
