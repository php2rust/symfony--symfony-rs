//! Port of Symfony\Component\Notifier\Bridge\Discord\Embeds\DiscordFooterEmbedObject.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier Embeds/DiscordFooterEmbedObject.php

symfony_notifier::array_builder! {
    /// `class DiscordFooterEmbedObject`.
    pub struct DiscordFooterEmbedObject = "Symfony\\Component\\Notifier\\Bridge\\Discord\\Embeds\\DiscordFooterEmbedObject";
    /// `text($text)`.
    text("text": &str);
    /// `iconUrl($iconUrl)`.
    icon_url("icon_url": &str);
    /// `proxyIconUrl($proxyIconUrl)`.
    proxy_icon_url("proxy_icon_url": &str);
}

impl super::DiscordEmbedObjectInterface for DiscordFooterEmbedObject {
    fn to_array(&self) -> php2rs_compatibility_tools::value::PhpArray {
        self.array()
    }
}
