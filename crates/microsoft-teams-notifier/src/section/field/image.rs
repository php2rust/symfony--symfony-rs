//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Section\Field\Image.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Section/Field/Image.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `final class Image`.
#[derive(Debug, Clone, Default)]
pub struct Image {
    options: PhpArray,
}

impl Image {
    /// `new Image()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `image($imageUrl)`.
    #[must_use]
    pub fn image(mut self, image_url: &str) -> Self {
        self.options.insert("image", Value::from(image_url));
        self
    }

    /// `title($title)`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.options.insert("title", Value::from(title));
        self
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
