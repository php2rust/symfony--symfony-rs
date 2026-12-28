//! Port of Symfony\Component\Notifier\Bridge\Twitter\TwitterOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twitter-notifier TwitterOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_mime::part::File;
use symfony_notifier::message::MessageOptionsInterface;

/// One `$this->options['attach'][]` entry.
#[derive(Debug, Clone)]
pub struct MediaAttachment {
    /// `file`.
    pub file: File,
    /// `alt`.
    pub alt: String,
    /// `subtitles`: a file named `display_name.language_code.srt`.
    pub subtitles: Option<File>,
    /// `category`.
    pub category: Option<String>,
    /// `owners`.
    pub owners: Vec<String>,
}

/// `final class TwitterOptions implements MessageOptionsInterface`.
///
/// The `attach` entries hold `File` objects, which a `PhpArray` cannot
/// hold: they are kept beside the array ([`Self::attachments`]) and
/// [`MessageOptionsInterface::to_array`] leaves them out.
#[derive(Debug, Clone, Default)]
pub struct TwitterOptions {
    options: PhpArray,
    attach: Vec<MediaAttachment>,
}

/// `$options[$key][$sub] = $value`.
fn set_nested(options: &mut PhpArray, key: &str, sub: &str, value: Value) {
    let mut nested = match options.get(&Key::from(key)) {
        Some(Value::Array(nested)) => nested.clone(),
        _ => PhpArray::new(),
    };
    nested.insert(sub, value);
    options.insert(key, Value::Array(nested));
}

/// A list of strings.
fn strings(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|value| Value::from(*value)),
    ))
}

impl TwitterOptions {
    /// `TwitterOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Twitter\\TwitterOptions";

    /// `TwitterOptions::REPLY_MENTIONED_USERS`.
    pub const REPLY_MENTIONED_USERS: &'static str = "mentionedUsers";
    /// `TwitterOptions::REPLY_FOLLOWING`.
    pub const REPLY_FOLLOWING: &'static str = "following";

    /// `new TwitterOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self {
            options,
            attach: Vec::new(),
        }
    }

    /// `poll($choices, $duration)`.
    #[must_use]
    pub fn poll(mut self, choices: &[&str], duration: i64) -> Self {
        self.options.insert(
            "poll",
            Value::Array(PhpArray::from_iter([
                ("options", strings(choices)),
                ("duration_minutes", Value::Int(duration)),
            ])),
        );
        self
    }

    /// `quote($tweetId)`.
    #[must_use]
    pub fn quote(mut self, tweet_id: &str) -> Self {
        self.options.insert("quote_tweet_id", Value::from(tweet_id));
        self
    }

    /// `inReplyTo($tweetId, $excludedUserIds)`.
    #[must_use]
    pub fn in_reply_to(mut self, tweet_id: &str, excluded_user_ids: &[&str]) -> Self {
        set_nested(
            &mut self.options,
            "reply",
            "in_reply_to_tweet_id",
            Value::from(tweet_id),
        );
        set_nested(
            &mut self.options,
            "reply",
            "exclude_reply_user_ids",
            strings(excluded_user_ids),
        );
        self
    }

    fn attach(
        mut self,
        file: File,
        alt: &str,
        subtitles: Option<File>,
        category: &str,
        extra_owners: &[&str],
    ) -> Self {
        self.attach.push(MediaAttachment {
            file,
            alt: alt.to_owned(),
            subtitles,
            category: Some(category.to_owned()),
            owners: extra_owners
                .iter()
                .map(|owner| (*owner).to_owned())
                .collect(),
        });
        self
    }

    /// `attachImage($file, $alt, $extraOwners)`.
    #[must_use]
    pub fn attach_image(self, file: File, alt: &str, extra_owners: &[&str]) -> Self {
        self.attach(file, alt, None, "tweet_image", extra_owners)
    }

    /// `attachGif($file, $alt, $extraOwners)`.
    #[must_use]
    pub fn attach_gif(self, file: File, alt: &str, extra_owners: &[&str]) -> Self {
        self.attach(file, alt, None, "tweet_gif", extra_owners)
    }

    /// `attachVideo($file, $alt, $subtitles, $amplify, $extraOwners)`.
    #[must_use]
    pub fn attach_video(
        self,
        file: File,
        alt: &str,
        subtitles: Option<File>,
        amplify: bool,
        extra_owners: &[&str],
    ) -> Self {
        let category = if amplify {
            "amplify_video"
        } else {
            "tweet_video"
        };
        self.attach(file, alt, subtitles, category, extra_owners)
    }

    /// `replySettings($settings)`: one of the `REPLY_*` constants.
    #[must_use]
    pub fn reply_settings(mut self, settings: &str) -> Self {
        self.options.insert("reply_settings", Value::from(settings));
        self
    }

    /// `taggedUsers($userIds)`.
    #[must_use]
    pub fn tagged_users(mut self, user_ids: &[&str]) -> Self {
        set_nested(
            &mut self.options,
            "media",
            "tagged_user_ids",
            strings(user_ids),
        );
        self
    }

    /// `deepLink($url)`.
    #[must_use]
    pub fn deep_link(mut self, url: &str) -> Self {
        self.options
            .insert("direct_message_deep_link", Value::from(url));
        self
    }

    /// `place($placeId)`; see
    /// <https://developer.twitter.com/en/docs/twitter-api/v1/geo/places-near-location/api-reference/get-geo-search>.
    #[must_use]
    pub fn place(mut self, place_id: &str) -> Self {
        set_nested(&mut self.options, "geo", "place_id", Value::from(place_id));
        self
    }

    /// `forSuperFollowersOnly($flag)`.
    #[must_use]
    pub fn for_super_followers_only(mut self, flag: bool) -> Self {
        self.options
            .insert("for_super_followers_only", Value::from(flag));
        self
    }

    /// `$this->options['attach']`.
    #[must_use]
    pub fn attachments(&self) -> &[MediaAttachment] {
        &self.attach
    }
}

impl MessageOptionsInterface for TwitterOptions {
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
