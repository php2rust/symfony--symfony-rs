//! Port of Symfony\Component\Notifier\Bridge\Termii\TermiiOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/termii-notifier TermiiOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

symfony_notifier::array_options! {
    /// `final class TermiiOptions implements MessageOptionsInterface`.
    pub struct TermiiOptions = "Symfony\\Component\\Notifier\\Bridge\\Termii\\TermiiOptions";
    recipient_id: |_options| None;
    /// `channel($channel)`.
    channel("channel": &str);
    /// `type($type)`.
    r#type("type": &str);
}

impl TermiiOptions {
    /// `media($url, $caption = '')`.
    #[must_use]
    pub fn media(self, url: &str, caption: &str) -> Self {
        self.set(
            "media",
            Value::Array(PhpArray::from_iter([
                ("url", Value::from(url)),
                ("caption", Value::from(caption)),
            ])),
        )
    }
}
