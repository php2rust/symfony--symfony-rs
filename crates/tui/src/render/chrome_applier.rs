//! `Symfony\Component\Tui\Render\ChromeApplier`: draws a widget's chrome
//! (padding, border, background, text alignment) around its content.
//!
//! Upstream: symfony/tui Render/ChromeApplier.php
#![expect(
    clippy::disallowed_types,
    reason = "the applier reaches the renderer that owns it, which is shared"
)]
#![expect(clippy::unused_self, reason = "upstream's public instance methods")]

use std::rc::{Rc, Weak};

use super::{RenderContext, WidgetRendererInterface};
use crate::ansi::AnsiUtils;
use crate::style::{Style, TextAlign};
use crate::widget::{Lines, WidgetRef};

/// The visible width of a line, as an int.
fn width(line: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(line)).unwrap_or(i64::MAX)
}

/// `str_repeat(' ', $count)`.
fn spaces(count: i64) -> Vec<u8> {
    vec![b' '; usize::try_from(count).unwrap_or(0)]
}

/// `ChromeApplier`.
pub struct ChromeApplier {
    widget_renderer: Weak<dyn WidgetRendererInterface>,
}

impl ChromeApplier {
    /// `new ChromeApplier($widgetRenderer)`.
    #[must_use]
    pub const fn new(widget_renderer: Weak<dyn WidgetRendererInterface>) -> Self {
        Self { widget_renderer }
    }

    /// Wrap the content lines in the style's padding and border, aligned
    /// and filled with the style's background, `width` columns wide.
    #[must_use]
    pub fn apply(
        &self,
        lines: Lines,
        width_columns: i64,
        style: &Style,
        widget: &WidgetRef,
    ) -> Lines {
        let border = style.get_border();
        let padding = style.get_padding();
        let mut border_left = border.map_or(0, |b| b.left);
        let mut border_right = border.map_or(0, |b| b.right);
        let border_top = border.map_or(0, |b| b.top);
        let border_bottom = border.map_or(0, |b| b.bottom);
        let mut padding_left = padding.map_or(0, |p| p.left);
        let mut padding_right = padding.map_or(0, |p| p.right);
        let padding_top = padding.map_or(0, |p| p.top);
        let padding_bottom = padding.map_or(0, |p| p.bottom);

        let has_vertical_padding = padding_top != 0 || padding_bottom != 0;
        let has_horizontal_padding = padding_left != 0 || padding_right != 0;
        let has_border =
            border_top != 0 || border_bottom != 0 || border_left != 0 || border_right != 0;

        if !has_border
            && !has_horizontal_padding
            && !has_vertical_padding
            && style.is_plain()
            && style.get_text_align().is_none()
        {
            return lines;
        }

        if lines.is_empty() && !has_vertical_padding && border_top == 0 && border_bottom == 0 {
            return Vec::new();
        }

        let outer_style = self.resolve_outer_style(widget);

        // Clamp the border before the padding: a border alone can be wider
        // than the box (1 column each side in a 2-column container).
        let mut border = border.cloned();
        let max_horizontal_border = (width_columns - 1).max(0);
        if border_left + border_right > max_horizontal_border
            && let Some(b) = &mut border
        {
            border_left = border_left.min(max_horizontal_border);
            border_right = border_right.min((max_horizontal_border - border_left).max(0));
            b.left = border_left;
            b.right = border_right;
        }

        let inner_width = (width_columns - border_left - border_right).max(1);

        // Clamp the padding so at least 1 column is left for content.
        let max_horizontal_padding = (inner_width - 1).max(0);
        if padding_left + padding_right > max_horizontal_padding {
            padding_left = padding_left.min(max_horizontal_padding);
            padding_right = padding_right.min((max_horizontal_padding - padding_left).max(0));
        }

        let content_width = (inner_width - padding_left - padding_right).max(1);

        let processed_lines: Lines = lines
            .iter()
            .map(|line| AnsiUtils::truncate_to_width(line, content_width, b"...", false))
            .collect();

        if processed_lines.is_empty()
            && padding_top == 0
            && padding_bottom == 0
            && border_top == 0
            && border_bottom == 0
        {
            return Vec::new();
        }

        let styled_empty_line = style.apply(&spaces(inner_width));
        let repeat =
            |count: i64| vec![styled_empty_line.clone(); usize::try_from(count).unwrap_or(0)];
        let top_padding = repeat(padding_top);
        let bottom_padding = repeat(padding_bottom);

        // For center and right alignment, every line shifts by the offset
        // of the widest one, which keeps multi-line content (as FIGlet)
        // aligned within itself.
        let text_align = style.get_text_align().unwrap_or(TextAlign::Left);
        let align_pad_left = if text_align == TextAlign::Left {
            0
        } else {
            let max_content_width = processed_lines
                .iter()
                .map(|line| width(line))
                .max()
                .unwrap_or(0);
            let available_space = (content_width - max_content_width).max(0);
            match text_align {
                TextAlign::Center => available_space / 2,
                _ => available_space,
            }
        };

        let content_lines = processed_lines.iter().map(|line| {
            let mut line_with_pad = spaces(padding_left + align_pad_left);
            line_with_pad.extend_from_slice(line);
            let right_pad = spaces((inner_width - width(&line_with_pad)).max(0));
            line_with_pad.extend_from_slice(&right_pad);
            style.apply(&line_with_pad)
        });

        let inner_lines: Lines = top_padding
            .iter()
            .cloned()
            .chain(content_lines)
            .chain(bottom_padding)
            .collect();

        match &border {
            Some(border) => {
                border.wrap_lines(&inner_lines, inner_width, style, outer_style.as_deref())
            }
            None => inner_lines,
        }
    }

    /// The columns and rows inside the chrome, at least 1 each.
    #[must_use]
    pub fn compute_inner_dimensions(&self, columns: i64, rows: i64, style: &Style) -> (i64, i64) {
        let border = style.get_border();
        let padding = style.get_padding();
        let horizontal_chrome =
            border.map_or(0, |b| b.left + b.right) + padding.map_or(0, |p| p.left + p.right);
        let vertical_chrome =
            border.map_or(0, |b| b.top + b.bottom) + padding.map_or(0, |p| p.top + p.bottom);

        (
            (columns - horizontal_chrome).max(1),
            (rows - vertical_chrome).max(1),
        )
    }

    /// The offset of the content area: the top and left chrome.
    #[must_use]
    pub fn compute_chrome_offset(&self, style: &Style) -> (i64, i64) {
        let border = style.get_border();
        let padding = style.get_padding();

        (
            border.map_or(0, |b| b.top) + padding.map_or(0, |p| p.top),
            border.map_or(0, |b| b.left) + padding.map_or(0, |p| p.left),
        )
    }

    /// The context a widget renders its content in: the inner dimensions,
    /// and the style without its layout properties, which the Renderer
    /// owns.
    #[must_use]
    pub fn compute_inner_context(&self, context: &RenderContext, style: &Style) -> RenderContext {
        let (inner_columns, inner_rows) =
            self.compute_inner_dimensions(context.get_columns(), context.get_rows(), style);

        RenderContext::with(
            inner_columns,
            inner_rows,
            Some(Rc::new(context.get_style().without_layout_properties())),
            Some(Rc::clone(context.get_font_registry())),
            false,
        )
    }

    /// The merged style of the widget's ancestors, closer ones last; none
    /// for the root.
    fn resolve_outer_style(&self, widget: &WidgetRef) -> Option<Rc<Style>> {
        let mut ancestors = Vec::new();
        let mut parent = widget.base().get_parent();
        while let Some(widget) = parent {
            parent = widget.base().get_parent();
            ancestors.push(widget);
        }

        if ancestors.is_empty() {
            return None;
        }

        let renderer = self.widget_renderer.upgrade()?;
        let resolved_styles: Vec<Rc<Style>> = ancestors
            .iter()
            .rev()
            .map(|ancestor| renderer.resolve_style(ancestor))
            .collect();

        Some(Rc::new(Style::merge_all(
            resolved_styles.iter().map(|style| &**style),
        )))
    }
}
