//! Port of Symfony\Component\Notifier\Bridge\Esendex\EsendexTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/esendex-notifier EsendexTransport.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, auth_basic, get, request, status_code, str_or, text,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::EsendexOptions;

const HOST: &str = "api.esendex.com";

/// `Symfony\Component\HttpClient\Exception\JsonException`.
const JSON_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\JsonException";

/// `final class EsendexTransport extends AbstractTransport`.
pub struct EsendexTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    email: String,
    password: String,
    account_reference: String,
    from: String,
}

impl std::fmt::Debug for EsendexTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EsendexTransport")
            .field("email", &self.email)
            .field("account_reference", &self.account_reference)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl EsendexTransport {
    /// `EsendexTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Esendex\\EsendexTransport";

    /// `new EsendexTransport($email, $password, $accountReference, $from,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        email: &str,
        password: &str,
        account_reference: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            email: email.to_owned(),
            password: password.to_owned(),
            account_reference: account_reference.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "esendex://{}?accountreference={}&from={}",
            self.get_endpoint(),
            self.account_reference,
            self.from
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, EsendexOptions>(message)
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
        options.insert(
            "from",
            str_or(&sms.get_from(), Value::from(self.from.as_str())),
        );
        options.insert(
            "messages",
            Value::Array(PhpArray::list([Value::Array(array([
                ("to", Value::from(sms.get_phone())),
                ("body", Value::from(sms.subject())),
            ]))])),
        );
        if matches!(at(&options, "accountreference"), Value::Null) {
            options.insert(
                "accountreference",
                Value::from(self.account_reference.as_str()),
            );
        }

        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/v1.0/messagedispatcher",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([
                ("auth_basic", auth_basic(&self.email, &self.password)),
                (
                    "headers",
                    Value::Array(array([("Accept", Value::from("application/json"))])),
                ),
                ("json", Value::Array(array_filter(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Esendex server.")?;

        if 200 == status_code {
            let result = response
                .to_array(true)
                .map_err(|error| Error::from_throwable(Box::new(error)))?;
            let sent_message =
                SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());

            let message_id = get(get(get(at(&result, "batch"), "messageheaders"), 0), "id");
            if message_id.is_truthy() {
                sent_message.set_message_id(&text(message_id));
            }

            return Ok(sent_message);
        }

        let mut error_message = format!("Unable to send the SMS: error {status_code}.");

        match response.to_array(false) {
            Ok(result) => {
                let errors = at(&result, "errors");
                if errors.is_truthy() {
                    let error = get(errors, 0);
                    let _ = write!(
                        error_message,
                        " Details from Esendex: {}: \"{}\".",
                        text(get(error, "code")),
                        text(get(error, "description"))
                    );
                }
            }
            Err(error) if error.is_a(JSON_EXCEPTION) => {}
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        }

        Err(Error::http_transport(error_message, &response))
    }
}

symfony_notifier::abstract_transport!(EsendexTransport);
