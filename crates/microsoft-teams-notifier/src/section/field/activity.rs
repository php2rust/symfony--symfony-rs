//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Section\Field\Activity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Section/Field/Activity.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `final class Activity`.
#[derive(Debug, Clone, Default)]
pub struct Activity {
    options: PhpArray,
}

impl Activity {
    /// `new Activity()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `image($imageUrl)`.
    #[must_use]
    pub fn image(mut self, image_url: &str) -> Self {
        self.options.insert("activityImage", Value::from(image_url));
        self
    }

    /// `title($title)`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.options.insert("activityTitle", Value::from(title));
        self
    }

    /// `subtitle($subtitle)`.
    #[must_use]
    pub fn subtitle(mut self, subtitle: &str) -> Self {
        self.options
            .insert("activitySubtitle", Value::from(subtitle));
        self
    }

    /// `text($text)`.
    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.options.insert("activityText", Value::from(text));
        self
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
