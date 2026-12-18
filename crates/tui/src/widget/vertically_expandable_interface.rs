//! `Symfony\Component\Tui\Widget\VerticallyExpandableInterface`: a widget
//! that can fill the rows its parent leaves.
//!
//! Upstream: symfony/tui Widget/VerticallyExpandableInterface.php

/// `VerticallyExpandableInterface`.
pub trait VerticallyExpandableInterface {
    /// `expandVertically()`.
    fn expand_vertically(&self, expand: bool);

    /// `isVerticallyExpanded()`.
    fn is_vertically_expanded(&self) -> bool;
}
