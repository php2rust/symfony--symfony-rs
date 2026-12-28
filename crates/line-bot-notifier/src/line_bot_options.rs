//! Port of Symfony\Component\Notifier\Bridge\LineBot\LineBotOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/line-bot-notifier LineBotOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::{at, text};

/// `final class LineBotOptions implements MessageOptionsInterface`.
///
/// See <https://developers.line.biz/en/reference/messaging-api/#send-push-message-request-body>.
#[derive(Debug, Clone, Default)]
pub struct LineBotOptions {
    options: PhpArray,
}

impl LineBotOptions {
    /// `LineBotOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\LineBot\\LineBotOptions";

    /// `new LineBotOptions($options)`.
    #[must_use]
    pub const fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `to($id)`: the ID of the target recipient.
    ///
    /// See <https://developers.line.biz/en/docs/messaging-api/getting-user-ids/>.
    #[must_use]
    pub fn to(mut self, id: &str) -> Self {
        self.options.insert("to", Value::from(id));
        self
    }
}

impl MessageOptionsInterface for LineBotOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        match at(&self.options, "to") {
            Value::Null => None,
            to => Some(text(to)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
