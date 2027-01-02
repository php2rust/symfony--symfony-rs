//! Port of Symfony\Component\Notifier\Bridge\Matrix\MatrixTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/matrix-notifier MatrixTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::{rawurlencode, urlencode};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, request, status_code, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};
use symfony_uid::AbstractUid as _;
use symfony_uid::uuid::Uuid;

use crate::MatrixOptions;

/// Not all message types are supported by the Matrix API.
const SUPPORTED_MSG_TYPES_BY_API: [&str; 8] = [
    "m.text",
    "m.emote",
    "m.notice",
    "m.image",
    "m.file",
    "m.audio",
    "m.video",
    "m.key.verification",
];

/// `final class MatrixTransport extends AbstractTransport`.
pub struct MatrixTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
}

impl std::fmt::Debug for MatrixTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatrixTransport")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

/// `$response->toArray()` (throwing).
fn to_array_throw(response: &Response) -> Result<PhpArray> {
    response
        .to_array(true)
        .map_err(|error| Error::from_throwable(Box::new(error)))
}

/// `urlencode($value)` / `rawurlencode($value)` as a string.
fn encoded(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl MatrixTransport {
    /// `MatrixTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Matrix\\MatrixTransport";

    /// `new MatrixTransport($accessToken, $ssl, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        ssl: bool,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        let base = AbstractTransport::new(dispatcher);
        base.set_ssl(Some(ssl));

        Ok(Self {
            base,
            client: http_client(client)?,
            access_token: access_token.to_owned(),
        })
    }

    /// `getEndpoint($full)`: the host and port, with the scheme when
    /// `$full` (Matrix has no default host).
    fn get_endpoint(&self, full: bool) -> String {
        let (host, port) = self.base.host_and_port();
        let mut endpoint = if full {
            format!("{}://", self.base.http_scheme())
        } else {
            String::new()
        };
        endpoint.push_str(host.as_deref().unwrap_or_default());
        if let Some(port) = port.filter(|&port| 0 != port) {
            endpoint = format!("{endpoint}:{port}");
        }
        endpoint.trim_end_matches('/').to_owned()
    }

    fn dsn_string(&self) -> String {
        format!("matrix://{}", self.get_endpoint(false))
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, MatrixOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let opts = message.options();
        if let Some(opts) = &opts
            && !(&**opts as &dyn Any).is::<MatrixOptions>()
        {
            return Err(Error::unsupported_options(
                Self::CLASS,
                MatrixOptions::CLASS,
                &opts.class(),
            ));
        }

        let mut options = opts
            .as_ref()
            .map_or_else(PhpArray::new, |opts| opts.to_array());

        // `$options['msgtype'] ??= 'm.text'`.
        if at(&options, "msgtype").is_null() {
            options.insert("msgtype", Value::from("m.text"));
        }

        let msgtype = at(&options, "msgtype");
        let supported = match msgtype {
            Value::String(msgtype) => SUPPORTED_MSG_TYPES_BY_API
                .iter()
                .any(|supported| supported.as_bytes() == msgtype.as_bytes()),
            _ => false,
        };
        if !supported {
            return Err(Error::logic(format!(
                "Unsupported message type: \"{}\". Only \"{}\" are supported by Matrix Client-Server API v3.",
                text(msgtype),
                SUPPORTED_MSG_TYPES_BY_API.join(", ")
            )));
        }

        let Some(recipient_id) = chat.recipient_id() else {
            return Err(Error::logic("Recipient id is required."));
        };

        let recipient = match recipient_id.chars().next() {
            Some('@') => self.get_direct_message_channel(&recipient_id)?,
            Some('!') => recipient_id.clone(),
            Some('#') => self.get_room_from_alias(&recipient_id)?,
            first => {
                return Err(Error::logic(format!(
                    "Only recipients starting with \"!\",\"@\",\"#\" are supported (\"{}\" given).",
                    first.map_or_default(String::from)
                )));
            }
        };

        let subject = chat.subject();
        options.insert("body", Value::from(subject.as_str()));
        if matches!(at(&options, "format"), Value::String(format) if format.as_bytes() == b"org.matrix.custom.html")
        {
            options.insert("formatted_body", Value::from(subject.as_str()));
            options.insert(
                "body",
                Value::from(encoded(&symfony_mime::php::strip_tags(subject.as_bytes()))),
            );
        }

        let response = self.request(
            "PUT",
            &format!(
                "/_matrix/client/v3/rooms/{}/send/{}/{}",
                encoded(&rawurlencode(recipient.as_bytes())),
                "m.room.message",
                Uuid::v4().to_string()
            ),
            array([("json", Value::Array(options))]),
        )?;

        let success = response
            .to_array(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "event_id")));

        Ok(sent_message)
    }

    /// `getRoomFromAlias($alias)`.
    fn get_room_from_alias(&self, alias: &str) -> Result<String> {
        let response = self.request(
            "GET",
            &format!(
                "/_matrix/client/v3/directory/room/{}",
                encoded(&urlencode(alias.as_bytes()))
            ),
            PhpArray::new(),
        )?;

        Ok(text(at(&to_array_throw(&response)?, "room_id")))
    }

    /// `createPrivateChannel($recipientId)`.
    fn create_private_channel(&self, recipient_id: &str) -> Result<PhpArray> {
        let invites = PhpArray::list([Value::from(recipient_id)]);
        let response = self.request(
            "POST",
            "/_matrix/client/v3/createRoom",
            array([(
                "json",
                Value::Array(array([
                    (
                        "creation_content",
                        Value::Array(array([("m.federate", Value::Bool(false))])),
                    ),
                    ("is_direct", Value::Bool(true)),
                    ("preset", Value::from("trusted_private_chat")),
                    ("invite", Value::Array(invites)),
                ])),
            )]),
        )?;

        to_array_throw(&response)
    }

    /// `getDirectMessageChannel($recipientId)`.
    fn get_direct_message_channel(&self, recipient_id: &str) -> Result<String> {
        let user_id = text(at(&self.get_whoami()?, "user_id"));
        let mut response = self.get_account_data(&user_id, "m.direct")?;
        match response.get(&Key::from(recipient_id)) {
            None | Some(Value::Null) => {
                let roomid = at(&self.create_private_channel(recipient_id)?, "room_id").clone();
                response.insert(recipient_id, Value::Array(PhpArray::list([roomid.clone()])));
                let user_id = text(at(&self.get_whoami()?, "user_id"));
                self.update_account_data(&user_id, "m.direct", response)?;

                Ok(text(&roomid))
            }
            Some(rooms) => Ok(text(symfony_notifier::transport::http_support::get(
                rooms, 0,
            ))),
        }
    }

    /// `updateAccountData($userId, $type, $data)`.
    fn update_account_data(&self, user_id: &str, r#type: &str, data: PhpArray) -> Result<()> {
        let response = self.request(
            "PUT",
            &format!(
                "/_matrix/client/v3/user/{}/account_data/{type}",
                encoded(&urlencode(user_id.as_bytes()))
            ),
            array([("json", Value::Array(data))]),
        )?;
        if !to_array_throw(&response)?.is_empty() {
            return Err(Error::http_transport(
                "Unable to update account data.",
                &response,
            ));
        }
        Ok(())
    }

    /// `getAccountData($userId, $type)`.
    fn get_account_data(&self, user_id: &str, r#type: &str) -> Result<PhpArray> {
        let response = self.request(
            "GET",
            &format!(
                "/_matrix/client/v3/user/{}/account_data/{type}",
                encoded(&urlencode(user_id.as_bytes()))
            ),
            PhpArray::new(),
        );
        let response = match response {
            Ok(response) => response,
            // the server returns a 404 until data of this type is stored
            // for the user
            Err(error)
                if error.get_response().is_some_and(|response| {
                    Value::Int(404).identical(&response.get_info(Some("http_code")))
                }) =>
            {
                return Ok(PhpArray::new());
            }
            Err(error) => return Err(error),
        };

        to_array_throw(&response)
    }

    /// `getWhoami()`.
    fn get_whoami(&self) -> Result<PhpArray> {
        let response = self.request("GET", "/_matrix/client/v3/account/whoami", PhpArray::new())?;

        to_array_throw(&response)
    }

    /// `request($method, $uri, $options)`: adds the access token, and
    /// turns an answer of 300 or more into a `TransportException`.
    fn request(&self, method: &str, uri: &str, mut options: PhpArray) -> Result<Response> {
        // `$options += ['auth_bearer' => ...]`.
        if !options.contains_key(&Key::from("auth_bearer")) {
            options.insert("auth_bearer", Value::from(self.access_token.as_str()));
        }
        let response = request(
            &self.client,
            method,
            &format!("{}{uri}", self.get_endpoint(true)),
            options,
        )?;

        let status_code = status_code(&response, "Could not reach the Matrix server.")?;

        if 300 <= status_code {
            let result = response.to_array(false).unwrap_or_default();
            let error = match at(&result, "error") {
                Value::Null => "unknown error".to_owned(),
                error => text(error),
            };
            let errcode = match at(&result, "errcode") {
                Value::Null => status_code.to_string(),
                errcode => text(errcode),
            };
            return Err(Error::http_transport(
                format!("Error: Matrix responded with \"{error} ({errcode})\""),
                &response,
            ));
        }

        Ok(response)
    }
}

symfony_notifier::abstract_transport!(MatrixTransport);
