//! Port of Symfony\Component\Notifier\Bridge\Discord\Embeds\DiscordMediaEmbedObject.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier Embeds/DiscordMediaEmbedObject.php

symfony_notifier::array_builder! {
    /// `class DiscordMediaEmbedObject`.
    pub struct DiscordMediaEmbedObject = "Symfony\\Component\\Notifier\\Bridge\\Discord\\Embeds\\DiscordMediaEmbedObject";
    /// `url($url)`.
    url("url": &str);
    /// `proxyUrl($proxyUrl)`.
    proxy_url("proxy_url": &str);
    /// `height($height)`.
    height("height": i64);
    /// `width($width)`.
    width("width": i64);
}

impl super::DiscordEmbedObjectInterface for DiscordMediaEmbedObject {
    fn to_array(&self) -> php2rs_compatibility_tools::value::PhpArray {
        self.array()
    }
}
