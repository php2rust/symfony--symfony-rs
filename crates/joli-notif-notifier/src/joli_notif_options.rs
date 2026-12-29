//! Port of Symfony\Component\Notifier\Bridge\JoliNotif\JoliNotifOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/joli-notif-notifier JoliNotifOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::{Error, Result};

/// `final class JoliNotifOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct JoliNotifOptions {
    icon_path: Option<String>,
    extra_options: PhpArray,
}

impl JoliNotifOptions {
    /// `JoliNotifOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\JoliNotif\\JoliNotifOptions";

    /// `new JoliNotifOptions($iconPath, $extraOptions)`.
    #[must_use]
    pub fn new(icon_path: Option<&str>, extra_options: PhpArray) -> Self {
        Self {
            icon_path: icon_path.map(str::to_owned),
            extra_options,
        }
    }

    /// `setIconPath($iconPath)`.
    #[must_use]
    pub fn set_icon_path(mut self, icon_path: &str) -> Self {
        self.icon_path = Some(icon_path.to_owned());
        self
    }

    /// `getIconPath()`.
    #[must_use]
    pub fn get_icon_path(&self) -> Option<&str> {
        self.icon_path.as_deref()
    }

    /// `setExtraOption($key, $value)`: an option that a program can use on
    /// some operating systems, such as `subtitle`, `sound` and `url`.
    #[must_use]
    pub fn set_extra_option(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.extra_options.insert(key, value.into());
        self
    }

    /// `getExtraOption($key)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the option does not exist.
    pub fn get_extra_option(&self, key: &str) -> Result<&Value> {
        self.extra_options
            .get(&Key::from(key))
            .filter(|value| !matches!(value, Value::Null))
            .ok_or_else(|| {
                Error::invalid_argument(format!(
                    "The extra option \"{key}\" cannot be fetched as it does not exist."
                ))
            })
    }

    /// `getExtraOptions()`.
    #[must_use]
    pub const fn get_extra_options(&self) -> &PhpArray {
        &self.extra_options
    }
}

impl MessageOptionsInterface for JoliNotifOptions {
    fn to_array(&self) -> PhpArray {
        PhpArray::from_iter([
            (
                "icon_path",
                self.icon_path.as_deref().map_or(Value::Null, Value::from),
            ),
            ("extra_options", Value::Array(self.extra_options.clone())),
        ])
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
