//! `Symfony\Component\Tui\Widget\ParentInterface`: a widget with
//! children.
//!
//! Upstream: symfony/tui Widget/ParentInterface.php

use super::WidgetRef;

/// `ParentInterface`.
pub trait ParentInterface {
    /// The children, in order.
    fn all(&self) -> Vec<WidgetRef>;
}
