//! `Symfony\Component\Tui\Widget\WidgetContainerInterface`: a parent
//! whose children can be added and removed.
//!
//! Upstream: symfony/tui Widget/WidgetContainerInterface.php

use super::{ParentInterface, WidgetRef};

/// `WidgetContainerInterface`.
pub trait WidgetContainerInterface: ParentInterface {
    /// `add()`.
    fn add(&self, widget: WidgetRef);

    /// `remove()`.
    fn remove(&self, widget: &WidgetRef);

    /// `clear()`.
    fn clear(&self);
}
