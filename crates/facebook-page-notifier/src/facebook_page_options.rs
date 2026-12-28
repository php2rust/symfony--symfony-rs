//! Port of Symfony\Component\Notifier\Bridge\FacebookPage\FacebookPageOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/facebook-page-notifier FacebookPageOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class FacebookPageOptions implements MessageOptionsInterface`:
/// the optional options of a Page feed post. The Graph API does not
/// publish to a personal profile.
#[derive(Debug, Clone, Default)]
pub struct FacebookPageOptions {
    link: Option<String>,
}

impl FacebookPageOptions {
    /// `FacebookPageOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FacebookPage\\FacebookPageOptions";

    /// Attach a URL preview to the Page post (Graph `link` parameter).
    #[must_use]
    pub fn link(mut self, url: &str) -> Self {
        self.link = Some(url.to_owned());
        self
    }

    /// `getLink()`.
    #[must_use]
    pub fn get_link(&self) -> Option<&str> {
        self.link.as_deref()
    }
}

impl MessageOptionsInterface for FacebookPageOptions {
    fn to_array(&self) -> PhpArray {
        match self.link.as_deref() {
            None | Some("") => PhpArray::new(),
            Some(link) => PhpArray::from_iter([("link", Value::from(link))]),
        }
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
