//! Port of Symfony\Component\Notifier\Bridge\Telegram\TelegramOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier TelegramOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::reply::markup::AbstractTelegramReplyMarkup;
use crate::reply::markup::button::inline_keyboard_button::set_nested;

symfony_notifier::array_options! {
    /// `final class TelegramOptions implements MessageOptionsInterface`.
    pub struct TelegramOptions = "Symfony\\Component\\Notifier\\Bridge\\Telegram\\TelegramOptions";
    recipient_id: |options| match options.get(&"chat_id".into()) {
        Some(Value::String(id)) => Some(id.to_string_lossy().into_owned()),
        _ => None,
    };
    /// `chatId($id)`.
    chat_id("chat_id": &str);
    /// `messageThreadId($threadId)`.
    message_thread_id("message_thread_id": i64);
    /// `parseMode($mode)`.
    parse_mode("parse_mode": &str);
    /// `disableWebPagePreview($bool)`.
    disable_web_page_preview("disable_web_page_preview": bool);
    /// `disableNotification($bool)`.
    disable_notification("disable_notification": bool);
    /// `protectContent($bool)`.
    protect_content("protect_content": bool);
    /// `hasSpoiler($bool)`.
    has_spoiler("has_spoiler": bool);
    /// `photo($url)`: a URL or a file id.
    photo("photo": &str);
    /// `replyTo($messageId)`.
    reply_to("reply_to_message_id": i64);
    /// `edit($messageId)`.
    edit("message_id": i64);
    /// `document($url)`.
    document("document": &str);
    /// `video($url)`.
    video("video": &str);
    /// `audio($url)`.
    audio("audio": &str);
    /// `animation($url)`.
    animation("animation": &str);
}

impl TelegramOptions {
    /// `PARSE_MODE_HTML`.
    pub const PARSE_MODE_HTML: &'static str = "HTML";
    /// `PARSE_MODE_MARKDOWN`.
    pub const PARSE_MODE_MARKDOWN: &'static str = "Markdown";
    /// `PARSE_MODE_MARKDOWN_V2`.
    pub const PARSE_MODE_MARKDOWN_V2: &'static str = "MarkdownV2";

    /// `$this->options['upload'][$key] = $path`.
    fn upload(mut self, key: &str, path: &str) -> Self {
        set_nested(self.options_mut(), "upload", key, Value::from(path));
        self
    }

    /// `uploadPhoto($path)`.
    #[must_use]
    pub fn upload_photo(self, path: &str) -> Self {
        self.upload("photo", path)
    }

    /// `uploadDocument($path)`.
    #[must_use]
    pub fn upload_document(self, path: &str) -> Self {
        self.upload("document", path)
    }

    /// `uploadVideo($path)`.
    #[must_use]
    pub fn upload_video(self, path: &str) -> Self {
        self.upload("video", path)
    }

    /// `uploadAudio($path)`.
    #[must_use]
    pub fn upload_audio(self, path: &str) -> Self {
        self.upload("audio", path)
    }

    /// `uploadAnimation($path)`.
    #[must_use]
    pub fn upload_animation(self, path: &str) -> Self {
        self.upload("animation", path)
    }

    /// `replyMarkup($markup)`.
    #[must_use]
    pub fn reply_markup(self, markup: &dyn AbstractTelegramReplyMarkup) -> Self {
        self.set("reply_markup", Value::Array(markup.to_array()))
    }

    /// `editCaption($messageId)`: edits the caption of a message that
    /// contains media, and does not send the media again. The subject of
    /// the message is the new caption.
    #[must_use]
    pub fn edit_caption(self, message_id: i64) -> Self {
        self.set("message_id", Value::Int(message_id))
            .set("edit_caption", Value::Bool(true))
    }

    /// `answerCallbackQuery($callbackQueryId, $showAlert = false,
    /// $cacheTime = 0)`.
    #[must_use]
    pub fn answer_callback_query(
        self,
        callback_query_id: &str,
        show_alert: bool,
        cache_time: i64,
    ) -> Self {
        let options = self
            .set("callback_query_id", Value::from(callback_query_id))
            .set("show_alert", Value::Bool(show_alert));
        if cache_time > 0 {
            options.set("cache_time", Value::Int(cache_time))
        } else {
            options
        }
    }

    /// `location($latitude, $longitude)`.
    #[must_use]
    pub fn location(self, latitude: f64, longitude: f64) -> Self {
        self.set(
            "location",
            Value::Array(PhpArray::from_iter([
                ("latitude", Value::Float(latitude)),
                ("longitude", Value::Float(longitude)),
            ])),
        )
    }

    /// `venue($latitude, $longitude, $title, $address)`.
    #[must_use]
    pub fn venue(self, latitude: f64, longitude: f64, title: &str, address: &str) -> Self {
        self.set(
            "venue",
            Value::Array(PhpArray::from_iter([
                ("latitude", Value::Float(latitude)),
                ("longitude", Value::Float(longitude)),
                ("title", Value::from(title)),
                ("address", Value::from(address)),
            ])),
        )
    }

    /// `sticker($url, $emoji = null)`.
    #[must_use]
    pub fn sticker(self, url: &str, emoji: Option<&str>) -> Self {
        self.set("sticker", Value::from(url))
            .set("emoji", emoji.map_or(Value::Null, Value::from))
    }

    /// `uploadSticker($path, $emoji = null)`.
    #[must_use]
    pub fn upload_sticker(self, path: &str, emoji: Option<&str>) -> Self {
        self.upload("sticker", path)
            .set("emoji", emoji.map_or(Value::Null, Value::from))
    }

    /// `contact($phoneNumber, $firstName, $lastName = null, $vCard = null)`.
    #[must_use]
    pub fn contact(
        self,
        phone_number: &str,
        first_name: &str,
        last_name: Option<&str>,
        v_card: Option<&str>,
    ) -> Self {
        let mut contact = PhpArray::from_iter([
            ("phone_number", Value::from(phone_number)),
            ("first_name", Value::from(first_name)),
        ]);
        if let Some(last_name) = last_name {
            contact.insert("last_name", Value::from(last_name));
        }
        if let Some(v_card) = v_card {
            contact.insert("vcard", Value::from(v_card));
        }
        self.set("contact", Value::Array(contact))
    }
}
