//! Port of Symfony\Component\Notifier\Bridge\Mastodon\MastodonOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mastodon-notifier MastodonOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mime::part::File;
use symfony_notifier::message::MessageOptionsInterface;

/// One `$this->options['attach'][]` entry.
#[derive(Debug, Clone)]
pub struct MediaAttachment {
    /// `file`.
    pub file: File,
    /// `thumbnail`.
    pub thumbnail: Option<File>,
    /// `description`.
    pub description: Option<String>,
    /// `focus`.
    pub focus: Option<String>,
}

/// `final class MastodonOptions implements MessageOptionsInterface`.
///
/// The `attach` entries hold `File` objects, which a `PhpArray` cannot
/// hold: they are kept beside the array ([`Self::attachments`]) and
/// [`MessageOptionsInterface::to_array`] leaves them out.
#[derive(Debug, Clone, Default)]
pub struct MastodonOptions {
    options: PhpArray,
    attach: Vec<MediaAttachment>,
}

impl MastodonOptions {
    /// `MastodonOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Mastodon\\MastodonOptions";

    /// `new MastodonOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self {
            options,
            attach: Vec::new(),
        }
    }

    /// `poll($choices, $expiresIn)`.
    #[must_use]
    pub fn poll(mut self, choices: &[&str], expires_in: i64) -> Self {
        let mut poll = PhpArray::new();
        poll.insert(
            "options",
            Value::Array(PhpArray::list(choices.iter().map(|c| Value::from(*c)))),
        );
        poll.insert("expires_in", Value::Int(expires_in));
        self.options.insert("poll", Value::Array(poll));
        self
    }

    /// `attachMedia($file, $thumbnail, $description, $focus)`.
    #[must_use]
    pub fn attach_media(
        mut self,
        file: File,
        thumbnail: Option<File>,
        description: Option<&str>,
        focus: Option<&str>,
    ) -> Self {
        self.attach.push(MediaAttachment {
            file,
            thumbnail,
            description: description.map(str::to_owned),
            focus: focus.map(str::to_owned),
        });
        self
    }

    /// `$this->options['attach']`.
    #[must_use]
    pub fn attachments(&self) -> &[MediaAttachment] {
        &self.attach
    }
}

impl MessageOptionsInterface for MastodonOptions {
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
