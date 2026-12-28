//! Port of Symfony\Component\Notifier\Bridge\Instagram\InstagramOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/instagram-notifier InstagramOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::{Error, Result};

/// `final class InstagramOptions implements MessageOptionsInterface`: an image feed post or a Reel.
#[derive(Debug, Clone)]
pub struct InstagramOptions {
    media_type: String,
    image_url: Option<String>,
    video_url: Option<String>,
    share_to_feed: Option<bool>,
}

impl Default for InstagramOptions {
    fn default() -> Self {
        Self {
            media_type: Self::MEDIA_TYPE_IMAGE.to_owned(),
            image_url: None,
            video_url: None,
            share_to_feed: None,
        }
    }
}

impl InstagramOptions {
    /// `InstagramOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Instagram\\InstagramOptions";
    pub const MEDIA_TYPE_IMAGE: &'static str = "IMAGE";
    pub const MEDIA_TYPE_REELS: &'static str = "REELS";

    /// `mediaType($mediaType)`: `REEL` is an alias of `REELS`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for another media type.
    pub fn media_type(mut self, media_type: &str) -> Result<Self> {
        self.media_type = match media_type.to_ascii_uppercase().as_str() {
            "REEL" => Self::MEDIA_TYPE_REELS.to_owned(),
            normalized
                if [Self::MEDIA_TYPE_IMAGE, Self::MEDIA_TYPE_REELS].contains(&normalized) =>
            {
                normalized.to_owned()
            }
            _ => {
                return Err(Error::invalid_argument(format!(
                    "Unsupported Instagram media type \"{media_type}\". Supported ones are \"{}\".",
                    [Self::MEDIA_TYPE_IMAGE, Self::MEDIA_TYPE_REELS].join("\", \"")
                )));
            }
        };
        Ok(self)
    }

    /// `getMediaType()`.
    #[must_use]
    pub fn get_media_type(&self) -> &str {
        &self.media_type
    }

    /// `imageUrl($url)`: makes this an image post.
    #[must_use]
    pub fn image_url(mut self, url: &str) -> Self {
        self.image_url = Some(url.to_owned());
        Self::MEDIA_TYPE_IMAGE.clone_into(&mut self.media_type);
        self
    }

    /// `getImageUrl()`.
    #[must_use]
    pub fn get_image_url(&self) -> Option<&str> {
        self.image_url.as_deref()
    }

    /// `videoUrl($url)`: makes this a Reel.
    #[must_use]
    pub fn video_url(mut self, url: &str) -> Self {
        self.video_url = Some(url.to_owned());
        Self::MEDIA_TYPE_REELS.clone_into(&mut self.media_type);
        self
    }

    /// `getVideoUrl()`.
    #[must_use]
    pub fn get_video_url(&self) -> Option<&str> {
        self.video_url.as_deref()
    }

    /// `shareToFeed($shareToFeed)`.
    #[must_use]
    pub fn share_to_feed(mut self, share_to_feed: bool) -> Self {
        self.share_to_feed = Some(share_to_feed);
        self
    }

    /// `getShareToFeed()`.
    #[must_use]
    pub fn get_share_to_feed(&self) -> Option<bool> {
        self.share_to_feed
    }
}

/// `array_filter($options, static fn ($value) => null !== $value && '' !==
/// $value)`.
fn not_blank<const N: usize>(options: [(&str, Option<&str>); N]) -> PhpArray {
    PhpArray::from_iter(
        options
            .into_iter()
            .filter_map(|(key, value)| Some((key, Value::from(value.filter(|v| !v.is_empty())?)))),
    )
}

impl MessageOptionsInterface for InstagramOptions {
    fn to_array(&self) -> PhpArray {
        let share_to_feed = self
            .share_to_feed
            .map(|share| if share { "true" } else { "false" });
        if self.media_type == Self::MEDIA_TYPE_REELS {
            not_blank([
                ("media_type", Some(Self::MEDIA_TYPE_REELS)),
                ("video_url", self.get_video_url()),
                ("share_to_feed", share_to_feed),
            ])
        } else {
            // Meta infers an image container from `image_url` alone:
            // `media_type` is not sent.
            not_blank([
                ("image_url", self.get_image_url()),
                ("share_to_feed", share_to_feed),
            ])
        }
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
