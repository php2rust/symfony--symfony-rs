//! Port of Symfony\Component\Notifier\Bridge\KazInfoTeh\KazInfoTehTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kaz-info-teh-notifier KazInfoTehTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::dom::{Document, LoadOptions, NodeId, NodeType, load_xml};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, request};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "kazinfoteh.org";

/// `class KazInfoTehTransport extends AbstractTransport`.
pub struct KazInfoTehTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    username: String,
    password: String,
    sender: String,
}

impl std::fmt::Debug for KazInfoTehTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KazInfoTehTransport")
            .field("username", &self.username)
            .field("sender", &self.sender)
            .finish_non_exhaustive()
    }
}

impl KazInfoTehTransport {
    /// `KazInfoTehTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\KazInfoTeh\\KazInfoTehTransport";

    /// `new KazInfoTehTransport($username, $password, $sender, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        username: &str,
        password: &str,
        sender: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            // the vendor endpoint is only served over plain HTTP
            base: AbstractTransport::new(dispatcher).without_ssl(),
            client: http_client(client)?,
            username: username.to_owned(),
            password: password.to_owned(),
            sender: sender.to_owned(),
        })
    }

    /// `getEndpoint()`: the default host gets port 9507 when no port is
    /// set.
    fn get_endpoint(&self) -> String {
        let (host, port) = self.base.host_and_port();
        let mut endpoint = host
            .filter(|host| !host.is_empty())
            .unwrap_or_else(|| HOST.to_owned());
        match port {
            None if endpoint == HOST => endpoint.push_str(":9507"),
            None => {}
            Some(port) => endpoint = format!("{endpoint}:{port}"),
        }
        endpoint
    }

    fn dsn_string(&self) -> String {
        format!(
            "kaz-info-teh://{}?sender={}",
            self.get_endpoint(),
            self.sender
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some_and(|sms| {
            let phone = sms.get_phone();
            phone.starts_with("77") && 11 == phone.len()
        })
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let sms = match message.downcast_ref::<SmsMessage>() {
            Some(sms) if Self::supports_message(message.as_ref()) => sms,
            _ => {
                return Err(Error::unsupported_message_type(
                    Self::CLASS,
                    SmsMessage::CLASS,
                    message.class(),
                ));
            }
        };

        let endpoint = format!("{}://{}/api", self.base.http_scheme(), self.get_endpoint());
        let from = sms.get_from();
        let originator = if from.is_empty() {
            self.sender.as_str()
        } else {
            &from
        };
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([(
                "query",
                Value::Array(array([
                    ("action", Value::from("sendmessage")),
                    ("username", Value::from(self.username.as_str())),
                    ("password", Value::from(self.password.as_str())),
                    ("recipient", Value::from(sms.get_phone())),
                    ("messagetype", Value::from("SMS:TEXT")),
                    ("originator", Value::from(originator)),
                    ("messagedata", Value::from(sms.subject())),
                ])),
            )]),
        )?;

        // The HTTP client's exception (its message has the URL, so the
        // password) is not kept as the previous exception.
        let unreachable =
            || Error::http_transport("Could not reach the remote KazInfoTeh server.", &response);
        let status_code = response.get_status_code().map_err(|_| unreachable())?;
        let content = response.get_content(false).map_err(|_| unreachable())?;

        // `@new \SimpleXMLElement($content)`.
        let Some((document, root)) = load_xml(content.as_bytes(), LoadOptions::default())
            .ok()
            .and_then(|loaded| loaded.document)
            .and_then(|document| document.document_element().map(|root| (document, root)))
        else {
            return Err(Error::http_transport(
                "Unable to send the SMS: \"Couldn't read response\".",
                &response,
            )
            .with_previous(Arc::new(Error::other(
                vec!["Exception".to_owned(), "Throwable".to_owned()],
                "String could not be parsed as XML",
            ))));
        };

        if 200 != status_code || "0" != child_string(&document, root, "statuscode") {
            let error = [
                child_string(&document, root, "statusmessage"),
                child_string(&document, root, "errormessage"),
            ]
            .into_iter()
            .find(|error| !error.is_empty())
            .unwrap_or_else(|| "unknown error".to_owned());

            return Err(Error::http_transport(
                format!("Unable to send the SMS: \"{error}\"."),
                &response,
            ));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

/// `(string) $element->{$name}`: the text of the first child element with
/// that name ("" when there is none).
fn child_string(document: &Document, parent: NodeId, name: &str) -> String {
    document
        .children(parent)
        .iter()
        .copied()
        .find(|&id| {
            document.node_type(id) == NodeType::Element && document.local_name(id) == Some(name)
        })
        .map_or_default(|element| {
            document
                .children(element)
                .iter()
                .filter(|&&id| matches!(document.node_type(id), NodeType::Text | NodeType::CData))
                .filter_map(|&id| document.node_value(id))
                .collect()
        })
}

symfony_notifier::abstract_transport!(KazInfoTehTransport);
