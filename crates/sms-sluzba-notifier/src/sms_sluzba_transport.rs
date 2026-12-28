//! Port of Symfony\Component\Notifier\Bridge\SmsSluzba\SmsSluzbaTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-sluzba-notifier SmsSluzbaTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, get, request, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};
use symfony_serializer::encoder::DecoderInterface;
use symfony_serializer::encoder::xml_encoder::XmlEncoder;

use crate::SmsSluzbaOptions;

const HOST: &str = "smsgateapi.sms-sluzba.cz";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class SmsSluzbaTransport extends AbstractTransport`.
pub struct SmsSluzbaTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    username: String,
    password: String,
}

impl std::fmt::Debug for SmsSluzbaTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsSluzbaTransport").finish_non_exhaustive()
    }
}

impl SmsSluzbaTransport {
    /// `SmsSluzbaTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SmsSluzba\\SmsSluzbaTransport";

    /// `new SmsSluzbaTransport($username, $password, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        username: &str,
        password: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            username: username.to_owned(),
            password: password.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("sms-sluzba://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, SmsSluzbaOptions>(message)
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
            "{}://{}/apixml30/receiver?login={}&password={}",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.username,
            self.password
        );

        let options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([("Content-Type", Value::from("text/xml"))])),
                ),
                (
                    "body",
                    Value::Array(array([(
                        "outgoing_message",
                        Value::Array(array([
                            // 0 = delivery report is not required; 20 = delivery report is required
                            ("dr_request", Value::Int(20)),
                            ("recipient", Value::from(sms.get_phone())),
                            ("text", Value::from(sms.subject())),
                            ("send_at", at(&options, "send_at").clone()),
                        ])),
                    )])),
                ),
            ]),
        )?;

        // No previous exception: its message would hold the URL with the
        // password.
        let reached = response.get_status_code().and_then(|status_code| {
            response
                .get_content(false)
                .map(|content| (status_code, content))
        });
        let (status_code, content) = match reached {
            Ok(reached) => reached,
            Err(error) if error.is_a(TRANSPORT) => {
                return Err(Error::http_transport(
                    "Could not reach the remote sms-sluzba.cz server.",
                    &response,
                ));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Unable to send the SMS: error {status_code}."),
                &response,
            ));
        }

        let xml_encoder = XmlEncoder::new(&PhpArray::new());
        let response_xml = xml_encoder
            .decode(content.as_bytes(), "xml", &PhpArray::new())
            .map_err(|error| Error::from_throwable(Box::new(error)))?;

        if let Value::String(message_text) = get(&response_xml, "message") {
            let id = text(get(&response_xml, "id"));
            let prefix: String = id.chars().take(3).collect();
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\" ({}).",
                    message_text.to_string_lossy(),
                    php2rs_compatibility_tools::value::ops::to_int(&Value::from(prefix.as_str()))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(get(&response_xml, "message"), "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmsSluzbaTransport);
