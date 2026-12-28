//! Port of Symfony\Component\Notifier\Bridge\Threads\ThreadsOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/threads-notifier ThreadsOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class ThreadsOptions implements MessageOptionsInterface`: a text, image or video post.
#[derive(Debug, Clone)]
pub struct ThreadsOptions {
    media_type: String,
    image_url: Option<String>,
    video_url: Option<String>,
}

impl Default for ThreadsOptions {
    fn default() -> Self {
        Self {
            media_type: Self::MEDIA_TYPE_TEXT.to_owned(),
            image_url: None,
            video_url: None,
        }
    }
}

impl ThreadsOptions {
    /// `ThreadsOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Threads\\ThreadsOptions";
    pub const MEDIA_TYPE_TEXT: &'static str = "TEXT";
    pub const MEDIA_TYPE_IMAGE: &'static str = "IMAGE";
    pub const MEDIA_TYPE_VIDEO: &'static str = "VIDEO";

    /// `mediaType($mediaType)`.
    #[must_use]
    pub fn media_type(mut self, media_type: &str) -> Self {
        self.media_type = media_type.to_ascii_uppercase();
        self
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

    /// `videoUrl($url)`: makes this a video post.
    #[must_use]
    pub fn video_url(mut self, url: &str) -> Self {
        self.video_url = Some(url.to_owned());
        Self::MEDIA_TYPE_VIDEO.clone_into(&mut self.media_type);
        self
    }

    /// `getVideoUrl()`.
    #[must_use]
    pub fn get_video_url(&self) -> Option<&str> {
        self.video_url.as_deref()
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

impl MessageOptionsInterface for ThreadsOptions {
    fn to_array(&self) -> PhpArray {
        let is = |media_type: &str| self.media_type == media_type;
        not_blank([
            ("media_type", Some(self.get_media_type())),
            (
                "image_url",
                self.get_image_url().filter(|_| is(Self::MEDIA_TYPE_IMAGE)),
            ),
            (
                "video_url",
                self.get_video_url().filter(|_| is(Self::MEDIA_TYPE_VIDEO)),
            ),
        ])
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
