//! Port of Symfony\Component\Notifier\Bridge\SpotHit\SpotHitTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/spot-hit-notifier SpotHitTransport.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, http_build_query, nullable, request, str_or, text,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "spot-hit.fr";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `Symfony\Contracts\HttpClient\Exception\HttpExceptionInterface`.
const HTTP: &str = "Symfony\\Contracts\\HttpClient\\Exception\\HttpExceptionInterface";

/// `Symfony\Contracts\HttpClient\Exception\DecodingExceptionInterface`.
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `$smsLong` and `$smsLongNBr`, set after construction.
#[derive(Debug, Clone, Copy, Default)]
struct LongSms {
    sms_long: Option<bool>,
    sms_long_nbr: Option<i64>,
}

/// `final class SpotHitTransport extends AbstractTransport`.
pub struct SpotHitTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    from: Option<String>,
    long: Mutex<LongSms>,
}

impl std::fmt::Debug for SpotHitTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpotHitTransport")
            .field("from", &self.from)
            .field("long", &self.long())
            .finish_non_exhaustive()
    }
}

impl SpotHitTransport {
    /// `SpotHitTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SpotHit\\SpotHitTransport";

    /// `new SpotHitTransport($token, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            from: from.map(str::to_owned),
            long: Mutex::new(LongSms::default()),
        })
    }

    fn long(&self) -> LongSms {
        *self.long.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setSmsLong($smsLong)`.
    pub fn set_sms_long(&self, sms_long: Option<bool>) -> &Self {
        self.long
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sms_long = sms_long;
        self
    }

    /// `setLongNBr($smsLongNBr)`.
    pub fn set_long_nbr(&self, sms_long_nbr: Option<i64>) -> &Self {
        self.long
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sms_long_nbr = sms_long_nbr;
        self
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let long = self.long();
        let query = http_build_query(&array([
            ("from", nullable(self.from.as_deref())),
            ("smslong", long.sms_long.map_or(Value::Null, Value::Bool)),
            (
                "smslongnbr",
                long.sms_long_nbr.map_or(Value::Null, Value::Int),
            ),
        ]));

        format!(
            "spothit://{}{}",
            self.get_endpoint(),
            if query.is_empty() {
                String::new()
            } else {
                format!("?{query}")
            }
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

        let long = self.long();
        let endpoint = format!(
            "{}://www.{}/api/envoyer/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([(
                "body",
                Value::Array(array([
                    ("key", Value::from(self.token.as_str())),
                    ("destinataires", Value::from(sms.get_phone())),
                    ("type", Value::from("premium")),
                    ("message", Value::from(sms.subject())),
                    (
                        "expediteur",
                        str_or(&sms.get_from(), nullable(self.from.as_deref())),
                    ),
                    ("smslong", long.sms_long.map_or(Value::Null, Value::Bool)),
                    (
                        "smslongnbr",
                        long.sms_long_nbr.map_or(Value::Null, Value::Int),
                    ),
                ])),
            )]),
        )?;

        let data = match response.to_array(true) {
            Ok(data) => data,
            Err(error) if error.is_a(TRANSPORT) => {
                return Err(Error::http_transport(
                    "Could not reach the remote SpotHit server.",
                    &response,
                )
                .with_previous(Arc::new(error)));
            }
            Err(error) if error.is_a(HTTP) || error.is_a(DECODING) => {
                return Err(Error::http_transport(
                    "Unexpected reply from the remote SpotHit server.",
                    &response,
                )
                .with_previous(Arc::new(error)));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if !at(&data, "resultat").is_truthy() {
            let errors = match at(&data, "erreurs") {
                Value::Array(errors) => errors.values().map(text).collect::<Vec<_>>().join(","),
                errors => text(errors),
            };
            let status_code = response.get_status_code().map_err(|error| {
                Error::http_transport("Could not reach the remote SpotHit server.", &response)
                    .with_previous(Arc::new(error))
            })?;
            return Err(Error::http_transport(
                format!("[HTTP {status_code}] Unable to send the SMS: error(s) \"{errors}\"."),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&data, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SpotHitTransport);
