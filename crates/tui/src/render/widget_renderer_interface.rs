//! `Symfony\Component\Tui\Render\WidgetRendererInterface`: what the
//! layout engine and the chrome applier render and measure widgets with.
//!
//! Upstream: symfony/tui Render/WidgetRendererInterface.php
#![expect(
    clippy::disallowed_types,
    reason = "resolved styles are shared, as PHP objects"
)]

use std::rc::Rc;

use super::{RenderContext, SharedLineBuffer};
use crate::Result;
use crate::style::Style;
use crate::widget::WidgetRef;

/// `WidgetRendererInterface`.
pub trait WidgetRendererInterface {
    /// Render a widget: its content, laid out and with its chrome,
    /// without flattening the cached buffers of its children.
    ///
    /// # Errors
    ///
    /// What the render throws, as a `RenderException` for a line too wide.
    fn render_widget_lines(
        &self,
        widget: &WidgetRef,
        context: &RenderContext,
    ) -> Result<SharedLineBuffer>;

    /// The widget's resolved style.
    fn resolve_style(&self, widget: &WidgetRef) -> Rc<Style>;

    /// The columns the widget's content needs, chrome included, at most
    /// `max_columns`.
    ///
    /// # Errors
    ///
    /// What the widget's render throws.
    fn measure_intrinsic_width(
        &self,
        widget: &WidgetRef,
        max_columns: i64,
        rows: i64,
    ) -> Result<i64>;
}
