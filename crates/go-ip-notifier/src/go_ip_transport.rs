//! Port of Symfony\Component\Notifier\Bridge\GoIp\GoIpTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/go-ip-notifier GoIpTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, request};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::GoIpOptions;

/// `AbstractTransport::HOST` (the transport has no own `HOST`).
const HOST: &str = "localhost";

/// `final class GoIpTransport extends AbstractTransport`.
pub struct GoIpTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    username: String,
    password: String,
    sim_slot: i64,
}

impl std::fmt::Debug for GoIpTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoIpTransport")
            .field("username", &self.username)
            .field("sim_slot", &self.sim_slot)
            .finish_non_exhaustive()
    }
}

/// `preg_match('/; ID:(.*?)$/i', trim($content), $result); $result[1] ??
/// false`: the text after the first `; ID:` that runs to the end without
/// a line break.
fn extract_message_id_from_content(content: &str) -> Option<String> {
    let content = content.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);
    let lower = content.to_ascii_lowercase();
    lower.match_indices("; id:").find_map(|(index, marker)| {
        let rest = &content[index + marker.len()..];
        (!rest.contains('\n')).then(|| rest.to_owned())
    })
}

impl GoIpTransport {
    /// `GoIpTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\GoIp\\GoIpTransport";

    /// `new GoIpTransport($username, $password, $simSlot, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        username: &str,
        password: &str,
        sim_slot: i64,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            username: username.to_owned(),
            password: password.to_owned(),
            sim_slot,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("goip://{}?sim_slot={}", self.get_endpoint(), self.sim_slot)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, GoIpOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let options = message.options();
        let go_ip_options = match &options {
            Some(options) => match (&**options as &dyn Any).downcast_ref::<GoIpOptions>() {
                Some(go_ip_options) => Some(go_ip_options),
                None => {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        GoIpOptions::CLASS,
                        &options.class(),
                    ));
                }
            },
            None => None,
        };

        if !sms.get_from().is_empty() {
            return Err(Error::logic(format!(
                "The \"{}\" transport does not support the \"From\" option.",
                Self::CLASS
            )));
        }

        let sim_slot = go_ip_options
            .and_then(GoIpOptions::get_sim_slot)
            .unwrap_or(self.sim_slot);
        let response = request(
            &self.client,
            "GET",
            &format!("{}://{}", self.base.http_scheme(), self.get_endpoint()),
            array([(
                "query",
                Value::Array(array([
                    ("u", Value::from(self.username.as_str())),
                    ("p", Value::from(self.password.as_str())),
                    ("l", Value::from(sim_slot)),
                    ("n", Value::from(sms.get_phone())),
                    ("m", Value::from(sms.subject())),
                ])),
            )]),
        )?;

        // The HTTP client's exception (its message has the URL, so the
        // password) is not kept as the previous exception.
        let unreachable = || Error::http_transport("Could not reach the GoIP gateway.", &response);
        let status_code = response.get_status_code().map_err(|_| unreachable())?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "The GoIP gateway has responded with a wrong http_code: \"{status_code}\" on the address: \"{}\".",
                    self.get_endpoint()
                ),
                &response,
            ));
        }

        let content = response.get_content(true).map_err(|_| unreachable())?;
        let content = String::from_utf8_lossy(content.as_bytes()).into_owned();

        let lower = content.to_ascii_lowercase();
        if lower.contains("error") || !lower.contains("sending") {
            return Err(Error::http_transport(
                format!("Could not send the message through GoIP. Response: \"{content}\"."),
                &response,
            ));
        }

        let Some(message_id) = extract_message_id_from_content(&content)
            .filter(|id| Value::from(id.as_str()).is_truthy())
        else {
            return Err(Error::http_transport(
                format!("Could not extract the message id from the GoIP response: \"{content}\"."),
                &response,
            ));
        };

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&message_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(GoIpTransport);
