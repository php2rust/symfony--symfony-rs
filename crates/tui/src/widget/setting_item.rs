//! `Symfony\Component\Tui\Widget\SettingItem`: a single item of a
//! `SettingsListWidget`.
//!
//! The label and description are stored verbatim and rendered as-is;
//! only the current value is sanitized. See `TextWidget` for the
//! raw-passthrough contract: sanitize an untrusted label or description
//! upstream with `string_utils::strip_control_bytes()`.
//!
//! Upstream: symfony/tui Widget/SettingItem.php
#![expect(
    clippy::disallowed_types,
    reason = "the submenu's done callback is shared with the code that closes it, as a PHP closure"
)]

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use super::WidgetRef;
use super::util::string_utils;
use crate::{Exception, Result};

/// The callback a submenu calls when it is done: `callable(?string): void`,
/// with the selected value, or `None` when it was cancelled.
pub type SubmenuDone = Rc<dyn Fn(Option<&[u8]>)>;

/// `SubmenuFactory`: `callable(string, callable(?string): void):
/// (FocusableInterface&AbstractWidget)`, from the current value and the
/// done callback to the submenu widget (which must be focusable).
pub type SubmenuFactory = Box<dyn Fn(&[u8], SubmenuDone) -> WidgetRef>;

/// `SettingItem`.
pub struct SettingItem {
    id: String,
    label: Vec<u8>,
    current_value: RefCell<Vec<u8>>,
    description: Option<Vec<u8>>,
    values: Vec<Vec<u8>>,
    submenu: Option<SubmenuFactory>,
}

impl fmt::Debug for SettingItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingItem")
            .field("id", &self.id)
            .field("label", &String::from_utf8_lossy(&self.label))
            .field(
                "current_value",
                &String::from_utf8_lossy(&self.current_value.borrow()),
            )
            .field("has_submenu", &self.submenu.is_some())
            .finish_non_exhaustive()
    }
}

/// `StringUtils::stripControlBytes(StringUtils::sanitizeUtf8($value))`.
fn clean_value(value: &[u8]) -> Vec<u8> {
    string_utils::strip_control_bytes(&string_utils::sanitize_utf8(value))
}

impl SettingItem {
    /// `new SettingItem($id, $label, $currentValue)`: no description, no
    /// values to cycle through and no submenu.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<Vec<u8>>,
        current_value: impl AsRef<[u8]>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            current_value: RefCell::new(clean_value(current_value.as_ref())),
            description: None,
            values: Vec::new(),
            submenu: None,
        }
    }

    /// The item with a `$description`.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<Vec<u8>>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The item with predefined `$values` for cycling (empty = no
    /// cycling).
    #[must_use]
    pub fn with_values<V: Into<Vec<u8>>>(mut self, values: impl IntoIterator<Item = V>) -> Self {
        self.values = values.into_iter().map(Into::into).collect();
        self
    }

    /// The item with a `$submenu` factory.
    #[must_use]
    pub fn with_submenu(
        mut self,
        submenu: impl Fn(&[u8], SubmenuDone) -> WidgetRef + 'static,
    ) -> Self {
        self.submenu = Some(Box::new(submenu));
        self
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getLabel()`.
    #[must_use]
    pub fn get_label(&self) -> &[u8] {
        &self.label
    }

    /// `getDescription()`.
    #[must_use]
    pub fn get_description(&self) -> Option<&[u8]> {
        self.description.as_deref()
    }

    /// `getValues()`.
    #[must_use]
    pub fn get_values(&self) -> &[Vec<u8>] {
        &self.values
    }

    /// `getCurrentValue()`.
    #[must_use]
    pub fn get_current_value(&self) -> Vec<u8> {
        self.current_value.borrow().clone()
    }

    /// `setCurrentValue()`: sanitized.
    pub fn set_current_value(&self, value: &[u8]) {
        self.current_value.replace(clean_value(value));
    }

    /// `hasValues()`.
    #[must_use]
    pub fn has_values(&self) -> bool {
        !self.values.is_empty()
    }

    /// `hasSubmenu()`.
    #[must_use]
    pub const fn has_submenu(&self) -> bool {
        self.submenu.is_some()
    }

    /// `getSubmenu()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when the item has no submenu.
    pub fn get_submenu(&self) -> Result<&SubmenuFactory> {
        self.submenu.as_ref().ok_or_else(|| {
            Exception::Logic("This setting item does not have a submenu.".to_owned())
        })
    }
}
