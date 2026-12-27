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

use super::{ArrayLineBuffer, RenderContext, SharedLineBuffer, WidgetRendererInterface};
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
        lines: SharedLineBuffer,
        width_columns: i64,
        style: &Style,
        widget: &WidgetRef,
    ) -> SharedLineBuffer {
        if is_identity(style) {
            return lines;
        }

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
        if lines.count() == 0 && !has_vertical_padding && border_top == 0 && border_bottom == 0 {
            return ArrayLineBuffer::shared(Vec::new());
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

        let (processed_lines, processed_widths): (Lines, Vec<i64>) = lines
            .iter()
            .map(|line| {
                let line_width = width(line);
                if line_width <= content_width {
                    return (line.to_vec(), line_width);
                }

                let line = AnsiUtils::truncate_to_width(line, content_width, b"...", false);
                let line_width = width(&line);

                (line, line_width)
            })
            .unzip();

        if processed_lines.is_empty()
            && padding_top == 0
            && padding_bottom == 0
            && border_top == 0
            && border_bottom == 0
        {
            return ArrayLineBuffer::shared(Vec::new());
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
            let max_content_width = processed_widths.iter().copied().max().unwrap_or(0);
            let available_space = (content_width - max_content_width).max(0);
            match text_align {
                TextAlign::Center => available_space / 2,
                _ => available_space,
            }
        };

        let pad_left = padding_left + align_pad_left;
        let left_pad = spaces(pad_left);
        let content_lines =
            processed_lines
                .iter()
                .zip(&processed_widths)
                .map(|(line, &line_width)| {
                    let right_pad = spaces(inner_width - pad_left - line_width);
                    style.apply(&[left_pad.as_slice(), line, right_pad.as_slice()].concat())
                });

        let inner_lines: Lines = top_padding
            .iter()
            .cloned()
            .chain(content_lines)
            .chain(bottom_padding)
            .collect();

        ArrayLineBuffer::shared(match &border {
            Some(border) => {
                border.wrap_lines(&inner_lines, inner_width, style, outer_style.as_deref())
            }
            None => inner_lines,
        })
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

/// `isIdentity()`: whether the style leaves the lines as they are.
fn is_identity(style: &Style) -> bool {
    let has_border = style
        .get_border()
        .is_some_and(|b| b.top != 0 || b.right != 0 || b.bottom != 0 || b.left != 0);
    let has_padding = style
        .get_padding()
        .is_some_and(|p| p.top != 0 || p.right != 0 || p.bottom != 0 || p.left != 0);

    !has_border && !has_padding && style.get_text_align().is_none() && style.is_plain()
}
