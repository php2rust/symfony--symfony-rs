//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\LinkedInOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier LinkedInOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::notification::Notification;

use crate::share::{
    AbstractLinkedInShare, AuthorShare, LifecycleStateShare, ShareContentShare, VisibilityShare,
};

symfony_notifier::array_options! {
    /// `final class LinkedInOptions implements MessageOptionsInterface`.
    pub struct LinkedInOptions = "Symfony\\Component\\Notifier\\Bridge\\LinkedIn\\LinkedInOptions";
    recipient_id: |_options| None;
    /// `contentCertificationRecord($contentCertificationRecord)`.
    content_certification_record("contentCertificationRecord": &str);
    /// `firstPublishedAt($firstPublishedAt)`.
    first_published_at("firstPublishedAt": i64);
    /// `origin($origin)`.
    origin("origin": &str);
    /// `ugcOrigin($ugcOrigin)`.
    ugc_origin("ugcOrigin": &str);
    /// `versionTag($versionTag)`.
    version_tag("versionTag": &str);
}

impl LinkedInOptions {
    /// `LinkedInOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        let mut options = Self::default()
            .specific_content(&ShareContentShare::from_text(&notification.get_subject()));

        let content = notification.get_content();
        if Value::from(content.as_str()).is_truthy() {
            options = options.specific_content(&ShareContentShare::from_text(&content));
        }

        options
            .visibility(&VisibilityShare::default())
            .lifecycle_state(&LifecycleStateShare::default())
    }

    /// `lifecycleState($lifecycleStateOption)`.
    #[must_use]
    pub fn lifecycle_state(self, lifecycle_state_option: &LifecycleStateShare) -> Self {
        self.set(
            "lifecycleState",
            Value::from(lifecycle_state_option.lifecycle_state()),
        )
    }

    /// `specificContent($specificContent)`: sets
    /// `['specificContent']['com.linkedin.ugc.ShareContent']`.
    #[must_use]
    pub fn specific_content(mut self, specific_content: &ShareContentShare) -> Self {
        let mut content = match self.options().get(&Key::from("specificContent")) {
            Some(Value::Array(content)) => content.clone(),
            _ => PhpArray::new(),
        };
        content.insert(
            "com.linkedin.ugc.ShareContent",
            Value::Array(specific_content.to_array()),
        );
        self.options_mut()
            .insert("specificContent", Value::Array(content));
        self
    }

    /// `author($authorOption)`.
    #[must_use]
    pub fn author(self, author_option: &AuthorShare) -> Self {
        self.set("author", Value::from(author_option.author()))
    }

    /// `visibility($visibilityOption)`.
    #[must_use]
    pub fn visibility(self, visibility_option: &VisibilityShare) -> Self {
        self.set("visibility", Value::Array(visibility_option.to_array()))
    }

    /// `getAuthor()`.
    #[must_use]
    pub fn get_author(&self) -> Option<String> {
        match self.options().get(&Key::from("author")) {
            None | Some(Value::Null) => None,
            Some(author) => Some(symfony_notifier::transport::http_support::text(author)),
        }
    }
}
