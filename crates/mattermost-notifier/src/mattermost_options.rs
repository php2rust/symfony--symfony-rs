//! Port of Symfony\Component\Notifier\Bridge\Mattermost\MattermostOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mattermost-notifier MattermostOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::text;

/// `final class MattermostOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct MattermostOptions {
    options: PhpArray,
}

impl MattermostOptions {
    /// `MattermostOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Mattermost\\MattermostOptions";

    /// `new MattermostOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `recipient($id)`.
    #[must_use]
    pub fn recipient(mut self, id: &str) -> Self {
        self.options.insert("recipient_id", Value::from(id));
        self
    }
}

impl MessageOptionsInterface for MattermostOptions {
    /// `toArray()`: the options without `recipient_id`.
    fn to_array(&self) -> PhpArray {
        let mut options = self.options.clone();
        options.remove(&Key::from("recipient_id"));
        options
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("recipient_id")) {
            None | Some(Value::Null) => None,
            Some(id) => Some(text(id)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
