//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\Share\ShareMediaShare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier Share/ShareMediaShare.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::{Error, Result};

use super::{AbstractLinkedInShare, implode};

/// `class ShareMediaShare extends AbstractLinkedInShare`.
#[derive(Debug, Clone)]
pub struct ShareMediaShare {
    options: PhpArray,
}

impl ShareMediaShare {
    /// `ShareMediaShare::LEARN_MORE`.
    pub const LEARN_MORE: &'static str = "LEARN_MORE";
    /// `ShareMediaShare::APPLY_NOW` (with upstream's trailing space).
    pub const APPLY_NOW: &'static str = "APPLY_NOW ";
    /// `ShareMediaShare::DOWNLOAD`.
    pub const DOWNLOAD: &'static str = "DOWNLOAD";
    /// `ShareMediaShare::GET_QUOTE`.
    pub const GET_QUOTE: &'static str = "GET_QUOTE";
    /// `ShareMediaShare::SIGN_UP`.
    pub const SIGN_UP: &'static str = "SIGN_UP";
    /// `ShareMediaShare::SUBSCRIBE` (with upstream's trailing space).
    pub const SUBSCRIBE: &'static str = "SUBSCRIBE ";
    /// `ShareMediaShare::REGISTER`.
    pub const REGISTER: &'static str = "REGISTER";

    /// `ShareMediaShare::ALL`.
    pub const ALL: [&'static str; 7] = [
        Self::LEARN_MORE,
        Self::APPLY_NOW,
        Self::DOWNLOAD,
        Self::GET_QUOTE,
        Self::SIGN_UP,
        Self::SUBSCRIBE,
        Self::REGISTER,
    ];

    /// `new ShareMediaShare($text, $attributes, $inferredLocale,
    /// $landingPage, $landingPageTitle, $landingPageUrl)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a landing page title that is not in
    /// [`Self::ALL`].
    pub fn new(
        text: &str,
        attributes: PhpArray,
        inferred_locale: Option<&str>,
        landing_page: bool,
        landing_page_title: Option<&str>,
        landing_page_url: Option<&str>,
    ) -> Result<Self> {
        let mut description = PhpArray::new();
        description.insert("text", Value::from(text));
        description.insert("attributes", Value::Array(attributes));
        if let Some(locale) = inferred_locale.filter(|locale| Value::from(*locale).is_truthy()) {
            description.insert("inferredLocale", Value::from(locale));
        }
        let mut options = PhpArray::new();
        options.insert("description", Value::Array(description));

        let mut page = PhpArray::new();
        if landing_page || landing_page_url.is_some_and(|url| Value::from(url).is_truthy()) {
            page.insert(
                "landingPageUrl",
                landing_page_url.map_or(Value::Null, Value::from),
            );
        }

        if let Some(title) = landing_page_title {
            if !Self::ALL.contains(&title) {
                return Err(Error::logic(format!(
                    "\"{title}\" is not valid option, available options are \"{}\".",
                    implode(&Self::ALL)
                )));
            }

            page.insert("landingPageTitle", Value::from(title));
        }
        if !page.is_empty() {
            options.insert("landingPage", Value::Array(page));
        }

        Ok(Self { options })
    }

    /// `$this->options[$key]`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.options.get(&Key::from(key))
    }
}

impl AbstractLinkedInShare for ShareMediaShare {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
