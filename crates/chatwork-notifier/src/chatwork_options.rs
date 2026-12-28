//! Port of Symfony\Component\Notifier\Bridge\Chatwork\ChatworkOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/chatwork-notifier ChatworkOptions.php

use php2rs_compatibility_tools::value::Value;

symfony_notifier::array_options! {
    /// `class ChatworkOptions implements MessageOptionsInterface`.
    pub struct ChatworkOptions = "Symfony\\Component\\Notifier\\Bridge\\Chatwork\\ChatworkOptions";
    recipient_id: |_options| None;
    /// `to($userIds)`: an array of user ids or one user id.
    to("to": Value);
    /// `selfUnread($selfUnread)`.
    self_unread("selfUnread": bool);
}
