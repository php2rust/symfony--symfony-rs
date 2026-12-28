//! Port of Symfony\Component\Notifier\Bridge\Discord\Embeds\DiscordAuthorEmbedObject.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier Embeds/DiscordAuthorEmbedObject.php

symfony_notifier::array_builder! {
    /// `class DiscordAuthorEmbedObject`.
    pub struct DiscordAuthorEmbedObject = "Symfony\\Component\\Notifier\\Bridge\\Discord\\Embeds\\DiscordAuthorEmbedObject";
    /// `name($name)`.
    name("name": &str);
    /// `url($url)`.
    url("url": &str);
    /// `iconUrl($iconUrl)`.
    icon_url("icon_url": &str);
    /// `proxyIconUrl($proxyIconUrl)`.
    proxy_icon_url("proxy_icon_url": &str);
}

impl super::DiscordEmbedObjectInterface for DiscordAuthorEmbedObject {
    fn to_array(&self) -> php2rs_compatibility_tools::value::PhpArray {
        self.array()
    }
}
