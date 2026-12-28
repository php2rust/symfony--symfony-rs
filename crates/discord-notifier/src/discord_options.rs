//! Port of Symfony\Component\Notifier\Bridge\Discord\DiscordOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier DiscordOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::{Error, Result};

use crate::embeds::DiscordEmbedInterface;

/// `final class DiscordOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct DiscordOptions {
    recipient_id: Option<String>,
    options: PhpArray,
}

impl DiscordOptions {
    /// `DiscordOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Discord\\DiscordOptions";

    /// `new DiscordOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self {
            recipient_id: None,
            options,
        }
    }

    /// `recipient($id)`.
    #[must_use]
    pub fn recipient(mut self, id: &str) -> Self {
        self.recipient_id = Some(id.to_owned());
        self
    }

    /// `username($username)`.
    #[must_use]
    pub fn username(mut self, username: &str) -> Self {
        self.options.insert("username", Value::from(username));
        self
    }

    /// `avatarUrl($avatarUrl)`.
    #[must_use]
    pub fn avatar_url(mut self, avatar_url: &str) -> Self {
        self.options.insert("avatar_url", Value::from(avatar_url));
        self
    }

    /// `tts($tts)`.
    #[must_use]
    pub fn tts(mut self, tts: bool) -> Self {
        self.options.insert("tts", Value::from(tts));
        self
    }

    /// `addEmbed($embed)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` past 10 embeds.
    pub fn add_embed(mut self, embed: &dyn DiscordEmbedInterface) -> Result<Self> {
        let count = match self.options.get(&Key::from("embeds")) {
            Some(Value::Array(embeds)) => embeds.len(),
            _ => 0,
        };
        if count >= 10 {
            return Err(Error::logic(format!(
                "The \"{}\" only supports max 10 embeds.",
                Self::CLASS
            )));
        }
        crate::embeds::discord_embed::push(
            &mut self.options,
            "embeds",
            Value::Array(embed.to_array()),
        );
        Ok(self)
    }
}

impl MessageOptionsInterface for DiscordOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        self.recipient_id.clone()
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
