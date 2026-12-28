//! Port of Symfony\Component\Notifier\Bridge\Discord\Embeds\DiscordFieldEmbedObject.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier Embeds/DiscordFieldEmbedObject.php

symfony_notifier::array_builder! {
    /// `class DiscordFieldEmbedObject`.
    pub struct DiscordFieldEmbedObject = "Symfony\\Component\\Notifier\\Bridge\\Discord\\Embeds\\DiscordFieldEmbedObject";
    /// `name($name)`.
    name("name": &str);
    /// `value($value)`.
    value("value": &str);
    /// `inline($inline)`.
    inline("inline": bool);
}

impl super::DiscordEmbedObjectInterface for DiscordFieldEmbedObject {
    fn to_array(&self) -> php2rs_compatibility_tools::value::PhpArray {
        self.array()
    }
}
