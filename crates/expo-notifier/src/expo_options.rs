//! Port of Symfony\Component\Notifier\Bridge\Expo\ExpoOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expo-notifier ExpoOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class ExpoOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone)]
pub struct ExpoOptions {
    to: String,
    options: PhpArray,
    data: PhpArray,
}

macro_rules! setters {
    ($($(#[$meta:meta])* $name:ident($key:literal: $ty:ty);)*) => {
        $(
            $(#[$meta])*
            #[must_use]
            pub fn $name(mut self, value: $ty) -> Self {
                self.options.insert($key, Value::from(value));
                self
            }
        )*
    };
}

impl ExpoOptions {
    /// `ExpoOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Expo\\ExpoOptions";

    /// `new ExpoOptions($to, $options, $data)`.
    #[must_use]
    pub fn new(to: &str, options: PhpArray, data: PhpArray) -> Self {
        Self {
            to: to.to_owned(),
            options,
            data,
        }
    }

    setters! {
        /// `title($title)`.
        title("title": &str);
        /// `subtitle($subtitle)`.
        subtitle("subtitle": &str);
        /// `priority($priority)`.
        priority("priority": &str);
        /// `sound($sound)`.
        sound("sound": &str);
        /// `badge($badge)`.
        badge("badge": i64);
        /// `channelId($channelId)`.
        channel_id("channelId": &str);
        /// `categoryId($categoryId)`.
        category_id("categoryId": &str);
        /// `mutableContent($mutableContent)`.
        mutable_content("mutableContent": bool);
        /// `body($body)`.
        body("body": &str);
        /// `ttl($ttl)`.
        ttl("ttl": i64);
        /// `expiration($expiration)`.
        expiration("expiration": i64);
    }

    /// `data($data)`.
    #[must_use]
    pub fn data(mut self, data: PhpArray) -> Self {
        self.data = data;
        self
    }
}

impl MessageOptionsInterface for ExpoOptions {
    /// `array_merge($this->options, ['to' => ..., 'data' => ...])`.
    fn to_array(&self) -> PhpArray {
        let mut merged = PhpArray::new();
        for (key, value) in self.options.iter() {
            match key {
                // array_merge() renumbers integer keys.
                Key::Int(_) => {
                    let _ = merged.push(value.clone());
                }
                key @ Key::Str(_) => merged.insert(key.clone(), value.clone()),
            }
        }
        merged.insert("to", Value::from(self.to.as_str()));
        merged.insert("data", Value::Array(self.data.clone()));
        merged
    }

    fn recipient_id(&self) -> Option<String> {
        Some(self.to.clone())
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
