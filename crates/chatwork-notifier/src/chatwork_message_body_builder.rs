//! Port of Symfony\Component\Notifier\Bridge\Chatwork\ChatworkMessageBodyBuilder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/chatwork-notifier ChatworkMessageBodyBuilder.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::transport::http_support::{array, text};

/// `class ChatworkMessageBodyBuilder`.
#[derive(Debug, Clone, Default)]
pub struct ChatworkMessageBodyBuilder {
    to: PhpArray,
    body: String,
    self_unread: bool,
}

impl ChatworkMessageBodyBuilder {
    /// `to($userIds)`: an array of user ids, or one user id.
    #[must_use]
    pub fn to(mut self, user_ids: Value) -> Self {
        self.to = match user_ids {
            Value::Array(user_ids) => user_ids,
            user_id => PhpArray::list(vec![user_id]),
        };
        self
    }

    /// `body($body)`.
    #[must_use]
    pub fn body(mut self, body: &str) -> Self {
        body.clone_into(&mut self.body);
        self
    }

    /// `selfUnread($selfUnread)`.
    #[must_use]
    pub fn self_unread(mut self, self_unread: bool) -> Self {
        self.self_unread = self_unread;
        self
    }

    /// The private `$to` (the tests read it by reflection).
    #[must_use]
    pub fn to_property(&self) -> &PhpArray {
        &self.to
    }

    /// The private `$body`.
    #[must_use]
    pub fn body_property(&self) -> &str {
        &self.body
    }

    /// The private `$selfUnread`.
    #[must_use]
    pub fn self_unread_property(&self) -> bool {
        self.self_unread
    }

    /// `getMessageBody()`.
    #[must_use]
    pub fn get_message_body(&self) -> PhpArray {
        let mut content = String::new();
        for to in self.to.values() {
            let _ = writeln!(content, "[To:{}]", text(to));
        }
        content.push_str(&self.body);
        array([
            ("body", Value::from(content)),
            ("self_unread", Value::from(self.self_unread)),
        ])
    }
}
