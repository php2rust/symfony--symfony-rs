//! Port of Symfony\Component\Notifier\Bridge\Telegram\TelegramTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier TelegramTransport.php

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, get, http_build_query, nullable, request, text,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::TelegramOptions;

const HOST: &str = "api.telegram.org";

/// `Symfony\Contracts\HttpClient\Exception\DecodingExceptionInterface`.
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `EXCLUSIVE_OPTIONS`.
const EXCLUSIVE_OPTIONS: [&str; 11] = [
    "message_id",
    "callback_query_id",
    "photo",
    "location",
    "audio",
    "document",
    "video",
    "animation",
    "venue",
    "contact",
    "sticker",
];

/// The `MarkdownV2` characters to escape, outside markup; see
/// <https://core.telegram.org/bots/api#markdownv2-style>.
const MARKDOWN_V2_RESERVED: &str = r"/\\[\x01-\x7E]|\|\||^(?:\*\*)?>|!\[|([.!#+\-=|{}>])/m";

/// `final class TelegramTransport extends AbstractTransport`.
///
/// To get the chat id, send a message in Telegram with the user you want
/// and then execute `curl 'https://api.telegram.org/bot%token%/getUpdates'
/// | json_pp`.
pub struct TelegramTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    chat_channel: Option<String>,
    disable_https: bool,
}

impl std::fmt::Debug for TelegramTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramTransport")
            .field("chat_channel", &self.chat_channel)
            .field("disable_https", &self.disable_https)
            .finish_non_exhaustive()
    }
}

/// `isset($options[$key])`.
fn isset(options: &PhpArray, key: &str) -> bool {
    !at(options, key).is_null()
}

/// `getPath($options)`: the Bot API method.
fn get_path(options: &PhpArray) -> &'static str {
    [
        ("message_id", "editMessageText"),
        ("callback_query_id", "answerCallbackQuery"),
        ("photo", "sendPhoto"),
        ("location", "sendLocation"),
        ("audio", "sendAudio"),
        ("document", "sendDocument"),
        ("video", "sendVideo"),
        ("animation", "sendAnimation"),
        ("venue", "sendVenue"),
        ("contact", "sendContact"),
        ("sticker", "sendSticker"),
    ]
    .into_iter()
    .find(|(key, _)| isset(options, key))
    .map_or("sendMessage", |(_, path)| path)
}

/// `getAction($options)`.
fn get_action(options: &PhpArray) -> &'static str {
    if isset(options, "message_id") {
        "edit"
    } else if isset(options, "callback_query_id") {
        "answer callback query"
    } else {
        "post"
    }
}

/// `getTextOption($options)`: the key of the message text, if any.
fn get_text_option(options: &PhpArray) -> Option<&'static str> {
    [
        ("photo", Some("caption")),
        ("audio", Some("caption")),
        ("document", Some("caption")),
        ("video", Some("caption")),
        ("animation", Some("caption")),
        ("sticker", None),
        ("location", None),
        ("venue", None),
        ("contact", None),
    ]
    .into_iter()
    .find(|(key, _)| isset(options, key))
    .map_or(Some("text"), |(_, option)| option)
}

/// `expandOptions($options, ...$optionsForExpand)`.
fn expand_options(mut options: PhpArray, options_for_expand: &[&str]) -> PhpArray {
    for option_for_expand in options_for_expand {
        let key = Key::from(*option_for_expand);
        if isset(&options, option_for_expand) {
            if let Some(Value::Array(expanded)) = options.get(&key).cloned() {
                for (key, value) in expanded.iter() {
                    match key {
                        Key::Int(_) => {
                            let _ = options.push(value.clone());
                        }
                        Key::Str(_) => options.insert(key.clone(), value.clone()),
                    }
                }
            }
            options.remove(&key);
        }
    }
    options
}

/// `ensureExclusiveOptionsNotDuplicated($options)`.
fn ensure_exclusive_options_not_duplicated(options: &PhpArray) -> Result<()> {
    let used_exclusive_options: Vec<String> = options
        .keys()
        .map(|key| match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        })
        .filter(|key| EXCLUSIVE_OPTIONS.contains(&key.as_str()))
        .collect();
    if used_exclusive_options.len() > 1 {
        let used: Vec<&str> = used_exclusive_options.iter().map(String::as_str).collect();
        return Err(Error::multiple_exclusive_options_used(
            &used,
            &EXCLUSIVE_OPTIONS,
        ));
    }
    Ok(())
}

/// Escapes the reserved characters that Telegram would reject and leaves
/// the markup alone: paired markers (`*bold*`, `_italic_`, `` `code` ``,
/// `~strikethrough~`, `||spoiler||`, `[link](url)`), block quotations (`>`
/// at the start of a line) and custom emojis (`![`). Characters that are
/// already escaped are kept as they are.
fn escape_markdown_v2(text: &str) -> Result<String> {
    let regex = php_pcre::Pcre::new(MARKDOWN_V2_RESERVED.as_bytes())
        .map_err(|e| Error::logic(e.to_string()))?;
    let escaped = regex
        .replace_callback(text.as_bytes(), |m| match m.get(1).copied().flatten() {
            Some(reserved) => [b"\\".as_slice(), reserved].concat(),
            None => m.first().copied().flatten().unwrap_or_default().to_vec(),
        })
        .map_err(|e| Error::logic(e.to_string()))?;
    Ok(String::from_utf8_lossy(&escaped).into_owned())
}

impl TelegramTransport {
    /// `TelegramTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Telegram\\TelegramTransport";

    /// `new TelegramTransport($token, $chatChannel, $client, $dispatcher,
    /// $disableHttps)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        chat_channel: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        disable_https: bool,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            chat_channel: chat_channel.map(str::to_owned),
            disable_https,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let formatted_options = http_build_query(&array([
            ("channel", nullable(self.chat_channel.as_deref())),
            (
                "sslmode",
                if self.disable_https {
                    Value::from("disable")
                } else {
                    Value::Null
                },
            ),
        ]));

        let mut to_string = format!("telegram://{}", self.get_endpoint());
        if !formatted_options.is_empty() {
            to_string.push('?');
            to_string.push_str(&formatted_options);
        }
        to_string
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, TelegramOptions>(message)
    }

    /// The request options: `$options` after the uploads, the text, and
    /// the expanded `contact`, `location` and `venue` arrays.
    fn prepare(&self, chat: &ChatMessage) -> Result<(PhpArray, &'static str)> {
        let mut options = chat.options().map_or_else(PhpArray::new, |o| o.to_array());
        let mut options_container = "json";
        if !isset(&options, "chat_id") {
            let recipient = chat.recipient_id().unwrap_or_default();
            let chat_id = if recipient.is_empty() || recipient == "0" {
                nullable(self.chat_channel.as_deref())
            } else {
                Value::from(recipient.as_str())
            };
            options.insert("chat_id", chat_id);
        }
        let mut subject = chat.subject();

        let parse_mode = at(&options, "parse_mode");
        if parse_mode.is_null()
            || parse_mode.identical(&Value::from(TelegramOptions::PARSE_MODE_MARKDOWN_V2))
        {
            options.insert(
                "parse_mode",
                Value::from(TelegramOptions::PARSE_MODE_MARKDOWN_V2),
            );
            subject = escape_markdown_v2(&subject)?;
        }

        if isset(&options, "upload") {
            if let Value::Array(upload) = at(&options, "upload").clone() {
                for (option, path) in upload.iter() {
                    let path = PhpString::from(text(path));
                    let file = php_value::stream::fopen(path.as_bytes(), b"r")
                        .map_err(|e| Error::logic(e.to_string()))?
                        .map_or(Value::Bool(false), Value::Resource);
                    options.insert(option.clone(), file);
                }
            }
            options_container = "body";
            options.remove(&Key::from("upload"));
        }

        if let Some(message_option) = get_text_option(&options) {
            options.insert(message_option, Value::from(subject.as_str()));
        }
        Ok((options, options_container))
    }

    /// <https://core.telegram.org/bots/api>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let (options, options_container) = self.prepare(chat)?;
        let method = get_path(&options);
        ensure_exclusive_options_not_duplicated(&options)?;
        let options = expand_options(options, &["contact", "location", "venue"]);
        let protocol_schema = if self.disable_https { "http" } else { "https" };

        let endpoint = format!(
            "{protocol_schema}://{}/bot{}/{method}",
            self.get_endpoint(),
            self.token
        );

        let mut request_options = PhpArray::new();
        request_options.insert(options_container, Value::Array(array_filter(&options)));
        let response = request(&self.client, "POST", &endpoint, request_options)?;

        let unreachable =
            || Error::http_transport("Could not reach the remote Telegram server.", &response);

        let status_code = response.get_status_code().map_err(|_| unreachable())?;

        let result = match response.to_array(false) {
            Ok(result) => result,
            Err(error) if error.is_a(DECODING) => {
                return Err(Error::http_transport(
                    format!(
                        "Unable to {} the Telegram message: Invalid response.",
                        get_action(&options)
                    ),
                    &response,
                )
                .with_code(status_code));
            }
            Err(error) if error.is_a(TRANSPORT) => return Err(unreachable()),
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to {} the Telegram message: {} (code {}).",
                    get_action(&options),
                    text(at(&result, "description")),
                    php_value::ops::to_int(at(&result, "error_code"))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let message_id = get(at(&result, "result"), "message_id");
        if !message_id.is_null() {
            sent_message.set_message_id(&text(message_id));
        }

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(TelegramTransport);
