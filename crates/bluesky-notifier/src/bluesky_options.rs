//! Port of Symfony\Component\Notifier\Bridge\Bluesky\BlueskyOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/bluesky-notifier BlueskyOptions.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_mime::part::File;
use symfony_notifier::message::MessageOptionsInterface;

/// One `$this->options['attach'][]` entry.
#[derive(Debug, Clone)]
pub struct Media {
    /// `file`.
    pub file: File,
    /// `description`.
    pub description: String,
}

/// `$this->options['external']`: a website card.
#[derive(Debug, Clone)]
pub struct Card {
    /// `uri`.
    pub uri: String,
    /// `thumb`.
    pub thumb: File,
    /// `title`.
    pub title: String,
    /// `description`.
    pub description: String,
}

/// `final class BlueskyOptions implements MessageOptionsInterface`.
///
/// The `attach` and `external` entries hold `File` objects, which a
/// `PhpArray` cannot hold: they are kept beside the array
/// ([`Self::attachments`], [`Self::card`]) and
/// [`MessageOptionsInterface::to_array`] leaves them out.
#[derive(Debug, Clone, Default)]
pub struct BlueskyOptions {
    options: PhpArray,
    attach: Vec<Media>,
    external: Option<Card>,
}

impl BlueskyOptions {
    /// `BlueskyOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Bluesky\\BlueskyOptions";

    /// `new BlueskyOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self {
            options,
            attach: Vec::new(),
            external: None,
        }
    }

    /// `attachMedia($file, $description)`.
    #[must_use]
    pub fn attach_media(mut self, file: File, description: &str) -> Self {
        self.attach.push(Media {
            file,
            description: description.to_owned(),
        });
        self
    }

    /// `attachCard($uri, $thumb, $title, $description)`.
    #[must_use]
    pub fn attach_card(mut self, uri: &str, thumb: File, title: &str, description: &str) -> Self {
        self.external = Some(Card {
            uri: uri.to_owned(),
            thumb,
            title: title.to_owned(),
            description: description.to_owned(),
        });
        self
    }

    /// `$this->options['attach']`.
    #[must_use]
    pub fn attachments(&self) -> &[Media] {
        &self.attach
    }

    /// `$this->options['external']`.
    #[must_use]
    pub fn card(&self) -> Option<&Card> {
        self.external.as_ref()
    }
}

impl MessageOptionsInterface for BlueskyOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
