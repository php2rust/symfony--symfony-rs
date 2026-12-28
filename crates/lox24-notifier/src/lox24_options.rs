//! Port of Symfony\Component\Notifier\Bridge\Lox24\Lox24Options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lox24-notifier Lox24Options.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, Value};

use crate::{Type, VoiceLanguage};

symfony_notifier::array_options! {
    /// `final class Lox24Options implements MessageOptionsInterface`.
    pub struct Lox24Options = "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Lox24Options";
    recipient_id: |_options| None;
    /// `deleteTextAfterSending($deleteText)`: if true, LOX24 deletes the
    /// message from its database after delivery.
    delete_text_after_sending("delete_text": bool);
}

impl Lox24Options {
    /// `deliveryAt($deliveryAt)`: the delivery time (0, so "now", for
    /// `None`).
    #[must_use]
    pub fn delivery_at(self, delivery_at: Option<&DateTimeImmutable>) -> Self {
        self.set(
            "delivery_at",
            Value::Int(delivery_at.map_or(0, DateTimeImmutable::get_timestamp)),
        )
    }

    /// `voiceLanguage($language)`: `Auto` (detection from the text)
    /// removes the option.
    #[must_use]
    pub fn voice_language(mut self, language: VoiceLanguage) -> Self {
        if VoiceLanguage::Auto == language {
            self.options_mut().remove(&Key::from("voice_lang"));
            self
        } else {
            self.set("voice_lang", Value::from(language.value()))
        }
    }

    /// `type($type)`.
    #[must_use]
    pub fn r#type(self, r#type: Type) -> Self {
        self.set("type", Value::from(r#type.value()))
    }

    /// `callbackData($data)`: a string LOX24 sends back to the webhook.
    #[must_use]
    pub fn callback_data(self, data: Option<&str>) -> Self {
        self.set("callback_data", data.map_or(Value::Null, Value::from))
    }
}
