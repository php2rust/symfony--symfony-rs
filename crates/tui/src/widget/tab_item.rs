//! `Symfony\Component\Tui\Widget\TabItem`: a tab of a `TabsWidget`.
//!
//! Upstream: symfony/tui Widget/TabItem.php
#![expect(
    clippy::disallowed_types,
    reason = "the content is shared with the application, as a PHP object"
)]

use std::rc::Rc;

use super::WidgetRef;

/// `TabItem`.
#[derive(Clone)]
pub struct TabItem {
    id: String,
    label: String,
    content: WidgetRef,
}

impl TabItem {
    /// `new TabItem($id, $label, $content)`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, content: WidgetRef) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            content,
        }
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getLabel()`.
    #[must_use]
    pub fn get_label(&self) -> &str {
        &self.label
    }

    /// `getContent()`.
    #[must_use]
    pub fn get_content(&self) -> WidgetRef {
        Rc::clone(&self.content)
    }
}
