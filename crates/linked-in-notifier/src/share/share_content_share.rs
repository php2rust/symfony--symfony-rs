//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\Share\ShareContentShare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier Share/ShareContentShare.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::{Error, Result};

use super::{AbstractLinkedInShare, ShareMediaShare, implode};

/// `final class ShareContentShare extends AbstractLinkedInShare`.
#[derive(Debug, Clone)]
pub struct ShareContentShare {
    options: PhpArray,
}

impl ShareContentShare {
    /// `ShareContentShare::ARTICLE`.
    pub const ARTICLE: &'static str = "ARTICLE";
    /// `ShareContentShare::IMAGE`.
    pub const IMAGE: &'static str = "IMAGE";
    /// `ShareContentShare::NONE`.
    pub const NONE: &'static str = "NONE";
    /// `ShareContentShare::RICH`.
    pub const RICH: &'static str = "RICH";
    /// `ShareContentShare::VIDEO`.
    pub const VIDEO: &'static str = "VIDEO";
    /// `ShareContentShare::LEARNING_COURSE`.
    pub const LEARNING_COURSE: &'static str = "LEARNING_COURSE";
    /// `ShareContentShare::JOB`.
    pub const JOB: &'static str = "JOB";
    /// `ShareContentShare::QUESTION`.
    pub const QUESTION: &'static str = "QUESTION";
    /// `ShareContentShare::ANSWER`.
    pub const ANSWER: &'static str = "ANSWER";
    /// `ShareContentShare::CAROUSEL`.
    pub const CAROUSEL: &'static str = "CAROUSEL";
    /// `ShareContentShare::TOPIC`.
    pub const TOPIC: &'static str = "TOPIC";
    /// `ShareContentShare::NATIVE_DOCUMENT`.
    pub const NATIVE_DOCUMENT: &'static str = "NATIVE_DOCUMENT";
    /// `ShareContentShare::URN_REFERENCE`.
    pub const URN_REFERENCE: &'static str = "URN_REFERENCE";
    /// `ShareContentShare::LIVE_VIDEO`.
    pub const LIVE_VIDEO: &'static str = "LIVE_VIDEO";

    /// `ShareContentShare::ALL`.
    pub const ALL: [&'static str; 14] = [
        Self::ARTICLE,
        Self::IMAGE,
        Self::NONE,
        Self::RICH,
        Self::VIDEO,
        Self::LEARNING_COURSE,
        Self::JOB,
        Self::QUESTION,
        Self::ANSWER,
        Self::CAROUSEL,
        Self::TOPIC,
        Self::NATIVE_DOCUMENT,
        Self::URN_REFERENCE,
        Self::LIVE_VIDEO,
    ];

    /// `new ShareContentShare($text)` with the other arguments' defaults.
    #[must_use]
    pub fn from_text(text: &str) -> Self {
        let mut commentary = PhpArray::new();
        commentary.insert("attributes", Value::Array(PhpArray::new()));
        commentary.insert("text", Value::from(text));
        let mut options = PhpArray::new();
        options.insert("shareCommentary", Value::Array(commentary));
        options.insert("shareMediaCategory", Value::from(Self::NONE));
        Self { options }
    }

    /// `new ShareContentShare($text, $attributes, $inferredLocale, $media,
    /// $primaryLandingPageUrl, $shareMediaCategory)` (`$shareMediaCategory`
    /// is [`Self::NONE`] by default).
    ///
    /// # Errors
    ///
    /// A `LogicException` for a category that is not in [`Self::ALL`].
    pub fn new(
        text: &str,
        attributes: PhpArray,
        inferred_locale: Option<&str>,
        media: Option<&ShareMediaShare>,
        primary_landing_page_url: Option<&str>,
        share_media_category: &str,
    ) -> Result<Self> {
        let mut commentary = PhpArray::new();
        commentary.insert("attributes", Value::Array(attributes));
        commentary.insert("text", Value::from(text));
        if let Some(inferred_locale) = inferred_locale {
            commentary.insert("inferredLocale", Value::from(inferred_locale));
        }
        let mut options = PhpArray::new();
        options.insert("shareCommentary", Value::Array(commentary));

        if let Some(media) = media {
            options.insert("media", Value::Array(media.to_array()));
        }

        if let Some(url) = primary_landing_page_url {
            options.insert("primaryLandingPageUrl", Value::from(url));
        }

        if Value::from(share_media_category).is_truthy() {
            if !Self::ALL.contains(&share_media_category) {
                return Err(Error::logic(format!(
                    "\"{share_media_category}\" is not valid option, available options are \"{}\".",
                    implode(&Self::ALL)
                )));
            }

            options.insert("shareMediaCategory", Value::from(share_media_category));
        }

        Ok(Self { options })
    }

    /// `$this->options[$key]`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.options.get(&Key::from(key))
    }
}

impl AbstractLinkedInShare for ShareContentShare {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
