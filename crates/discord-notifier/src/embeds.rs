//! Port of the Embeds namespace of symfony/discord-notifier.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier Embeds/AbstractDiscordEmbed.php Embeds/AbstractDiscordEmbedObject.php Embeds/DiscordEmbedInterface.php Embeds/DiscordEmbedObjectInterface.php

pub mod discord_author_embed_object;
pub mod discord_embed;
pub mod discord_field_embed_object;
pub mod discord_footer_embed_object;
pub mod discord_media_embed_object;

pub use discord_author_embed_object::DiscordAuthorEmbedObject;
pub use discord_embed::DiscordEmbed;
pub use discord_field_embed_object::DiscordFieldEmbedObject;
pub use discord_footer_embed_object::DiscordFooterEmbedObject;
pub use discord_media_embed_object::DiscordMediaEmbedObject;
use php2rs_compatibility_tools::value::PhpArray;

/// `DiscordEmbedInterface` (`AbstractDiscordEmbed`).
pub trait DiscordEmbedInterface {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `DiscordEmbedObjectInterface` (`AbstractDiscordEmbedObject`).
pub trait DiscordEmbedObjectInterface {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}
