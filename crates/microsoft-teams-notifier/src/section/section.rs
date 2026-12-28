//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Section\Section.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Section/Section.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::action::ActionInterface;
use crate::append;
use crate::section::SectionInterface;
use crate::section::field::{Activity, Fact, Image};

/// `final class Section implements SectionInterface`.
#[derive(Debug, Clone, Default)]
pub struct Section {
    options: PhpArray,
}

impl Section {
    /// `new Section()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `title($title)`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.options.insert("title", Value::from(title));
        self
    }

    /// `text($text)`.
    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.options.insert("text", Value::from(text));
        self
    }

    /// `action($action)`.
    #[must_use]
    pub fn action(mut self, action: &dyn ActionInterface) -> Self {
        append(
            &mut self.options,
            "potentialAction",
            Value::Array(action.to_array()),
        );
        self
    }

    /// `activity($activity)`: its fields become the section's.
    #[must_use]
    pub fn activity(mut self, activity: &Activity) -> Self {
        for (key, element) in activity.to_array().iter() {
            self.options.insert(key.clone(), element.clone());
        }
        self
    }

    /// `image($image)`.
    #[must_use]
    pub fn image(mut self, image: &Image) -> Self {
        append(&mut self.options, "images", Value::Array(image.to_array()));
        self
    }

    /// `fact($fact)`.
    #[must_use]
    pub fn fact(mut self, fact: &Fact) -> Self {
        append(&mut self.options, "facts", Value::Array(fact.to_array()));
        self
    }

    /// `markdown($markdown)`.
    #[must_use]
    pub fn markdown(mut self, markdown: bool) -> Self {
        self.options.insert("markdown", Value::from(markdown));
        self
    }
}

impl SectionInterface for Section {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
