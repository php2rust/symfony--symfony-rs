//! `Symfony\Component\Tui\Render\Renderer`: renders a widget tree into
//! terminal lines.
//!
//! It resolves each widget's style from the style sheet, lays containers
//! out with the [`LayoutEngine`], renders leaf widgets at their inner
//! size, and draws their chrome with the [`ChromeApplier`].
//!
//! Upstream: symfony/tui Render/Renderer.php
#![expect(
    clippy::disallowed_types,
    reason = "the layout engine and the chrome applier reach back to the renderer, as PHP's \\$this"
)]

use std::cell::{Cell, Ref, RefCell};
use std::rc::{Rc, Weak};

use super::{
    ChromeApplier, LayoutEngine, PositionTracker, RenderContext, WidgetRect,
    WidgetRendererInterface,
};
use crate::ansi::AnsiUtils;
use crate::php::mb_scrub;
use crate::style::{Align, DefaultStyleSheet, Direction, Style, StyleSheet};
use crate::widget::figlet::FontRegistry;
use crate::widget::{ContainerWidget, Lines, WidgetRef};
use crate::{Exception, RenderException, Result};

/// The width of a line, as an int.
fn width(line: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(line)).unwrap_or(i64::MAX)
}

/// The number of lines, as an int.
fn count(lines: &[Vec<u8>]) -> i64 {
    i64::try_from(lines.len()).unwrap_or(i64::MAX)
}

/// `Renderer`.
pub struct Renderer {
    style_sheet: RefCell<StyleSheet>,
    font_registry: Rc<FontRegistry>,
    position_tracker: Rc<RefCell<PositionTracker>>,
    layout_engine: LayoutEngine,
    chrome_applier: ChromeApplier,
    current_columns: Cell<Option<i64>>,
}

impl Renderer {
    /// `new Renderer()`.
    #[must_use]
    pub fn new() -> Rc<Self> {
        Self::with(None, None)
    }

    /// `new Renderer($styleSheet, $fontRegistry)`: the style sheet is
    /// cloned (keeping a subclass's overrides, as `TailwindStylesheet`'s)
    /// with the default rules under it.
    #[must_use]
    pub fn with(
        style_sheet: Option<&StyleSheet>,
        font_registry: Option<Rc<FontRegistry>>,
    ) -> Rc<Self> {
        let font_registry = font_registry.unwrap_or_else(|| Rc::new(FontRegistry::new()));
        let style_sheet = match style_sheet {
            Some(style_sheet) => {
                let mut style_sheet = style_sheet.clone();
                style_sheet.merge_defaults(&DefaultStyleSheet::create());
                style_sheet
            }
            None => DefaultStyleSheet::create(),
        };

        Rc::new_cyclic(|this: &Weak<Self>| {
            let widget_renderer: Weak<dyn WidgetRendererInterface> = this.clone();
            let position_tracker = Rc::new(RefCell::new(PositionTracker::new()));
            Self {
                style_sheet: RefCell::new(style_sheet),
                layout_engine: LayoutEngine::new(
                    widget_renderer.clone(),
                    Rc::clone(&position_tracker),
                    Rc::clone(&font_registry),
                ),
                chrome_applier: ChromeApplier::new(widget_renderer),
                font_registry,
                position_tracker,
                current_columns: Cell::new(None),
            }
        })
    }

    /// `addStyleSheet()`: its rules override the current ones.
    pub fn add_style_sheet(&self, style_sheet: &StyleSheet) {
        self.style_sheet.borrow_mut().merge(style_sheet);
    }

    /// `getStyleSheet()`.
    #[must_use]
    pub fn get_style_sheet(&self) -> Ref<'_, StyleSheet> {
        self.style_sheet.borrow()
    }

    /// The position of a widget at the last render.
    #[must_use]
    pub fn get_widget_rect(&self, widget: &WidgetRef) -> Option<WidgetRect> {
        self.position_tracker.borrow().get_widget_rect(widget)
    }

    /// Render a widget tree into lines of `columns` columns at most.
    ///
    /// # Errors
    ///
    /// A `RenderException` for a line wider than its widget's columns, or
    /// what a widget's render throws.
    pub fn render(&self, root: &WidgetRef, columns: i64, rows: i64) -> Result<Lines> {
        let context = RenderContext::with(
            columns,
            rows,
            None,
            Some(Rc::clone(&self.font_registry)),
            true,
        );
        self.current_columns.set(Some(columns));
        self.position_tracker.borrow_mut().reset();
        let result = self.render_widget(root, &context)?;

        self.position_tracker
            .borrow_mut()
            .set_widget_rect(root, WidgetRect::new(0, 0, columns, count(&result)));

        Ok(result)
    }

    /// The font registry.
    #[must_use]
    pub const fn get_font_registry(&self) -> &Rc<FontRegistry> {
        &self.font_registry
    }

    fn render_container(
        &self,
        widget: &WidgetRef,
        container: &ContainerWidget,
        context: &RenderContext,
        resolved_style: &Style,
    ) -> Result<Lines> {
        // Hidden children take no layout space.
        let children: Vec<WidgetRef> = container
            .all()
            .into_iter()
            .filter(|child| self.resolve_style(child).get_hidden() != Some(true))
            .collect();

        let columns = context.get_columns();
        let rows = context.get_rows();

        if children.is_empty() {
            return Ok(self
                .chrome_applier
                .apply(Vec::new(), columns, resolved_style, widget));
        }

        let (inner_columns, inner_rows) =
            self.chrome_applier
                .compute_inner_dimensions(columns, rows, resolved_style);

        let direction = resolved_style
            .get_direction()
            .unwrap_or(Direction::Vertical);
        let gap = resolved_style.get_gap().unwrap_or(0);

        // The gap lines take the container's style, as a blank child line.
        let gap_line = (gap > 0).then(|| {
            let gap_content = vec![b' '; usize::try_from(inner_columns.max(1)).unwrap_or(1)];
            if resolved_style.is_plain() {
                gap_content
            } else {
                resolved_style.apply(&gap_content)
            }
        });

        // The absolute offset of the content area.
        if self.position_tracker.borrow().is_active() {
            let (parent_row, parent_col) = self.position_tracker.borrow().current_offset();
            let (chrome_top, chrome_left) =
                self.chrome_applier.compute_chrome_offset(resolved_style);
            self.position_tracker
                .borrow_mut()
                .push(parent_row + chrome_top, parent_col + chrome_left);
        }

        let align = resolved_style.get_align();
        let has_align = align.is_some_and(|align| align != Align::Left);
        let vertical_align = resolved_style.get_vertical_align();

        // A horizontal layout aligns shorter children (align-items).
        let mut child_lines = self.layout_engine.layout(
            &children,
            inner_columns,
            inner_rows,
            gap,
            direction,
            gap_line,
            if direction == Direction::Horizontal {
                vertical_align
            } else {
                None
            },
        )?;

        self.position_tracker.borrow_mut().pop();

        // The vertical alignment, when the widget owns its rows.
        if let Some(vertical_align) = vertical_align
            && count(&child_lines) < inner_rows
            && (context.should_fill_rows() || container.is_vertically_expanded())
        {
            let vertical_offset = self.layout_engine.compute_vertical_align_offset(
                count(&child_lines),
                inner_rows,
                vertical_align,
            );
            if vertical_offset > 0 {
                let top_pad = vec![Vec::new(); usize::try_from(vertical_offset).unwrap_or(0)];
                child_lines.splice(0..0, top_pad);
                self.position_tracker.borrow_mut().shift_content_positions(
                    &children,
                    0,
                    vertical_offset,
                );
            }
        }

        // Pad to the allocated rows, so the chrome (as the background)
        // covers the full height: a fill child (expanded, laid out in a
        // context that does not fill rows) fills its rows itself; a root
        // render pads only with a vertical alignment.
        let should_pad = (container.is_vertically_expanded() && !context.should_fill_rows())
            || (context.should_fill_rows() && vertical_align.is_some());
        while should_pad && count(&child_lines) < inner_rows {
            child_lines.push(Vec::new());
        }

        // The horizontal alignment, moving the tracked positions.
        if has_align && let Some(align) = align {
            let align_offset =
                self.layout_engine
                    .compute_align_offset(&child_lines, inner_columns, align);
            if align_offset > 0 {
                child_lines = self.layout_engine.shift_lines(&child_lines, align_offset);
                self.position_tracker.borrow_mut().shift_content_positions(
                    &children,
                    align_offset,
                    0,
                );
            }
        }

        Ok(self
            .chrome_applier
            .apply(child_lines, columns, resolved_style, widget))
    }
}

impl WidgetRendererInterface for Renderer {
    fn render_widget(&self, widget: &WidgetRef, context: &RenderContext) -> Result<Lines> {
        // The widget syncs its state before rendering.
        widget.before_render();

        // An unchanged widget at the same dimensions reuses its output,
        // skipping style resolution, layout, chrome and content.
        let cache_columns = context.get_columns();
        let cache_rows = context.get_rows();
        if let Some(cached) = widget.base().get_render_cache(cache_columns, cache_rows) {
            return Ok(cached);
        }

        // 1. The style: global, FQCN, state, then the widget's own.
        let resolved_style = self.resolve_style(widget);

        // Hidden widgets have no output and take no space.
        if resolved_style.get_hidden() == Some(true) {
            widget
                .base()
                .set_render_cache(Vec::new(), cache_columns, cache_rows);
            return Ok(Vec::new());
        }

        // 2. The max columns.
        let max_columns = resolved_style.get_max_columns();
        let context = match max_columns {
            Some(max_columns) if context.get_columns() > max_columns => {
                context.with_columns(max_columns)
            }
            _ => context.clone(),
        };

        // 3. The context with the resolved style.
        let styled_context = context.with_style(Rc::clone(&resolved_style));

        let lines = if let Some(container) = widget.as_container() {
            // 4. A container is laid out.
            self.render_container(widget, container, &styled_context, &resolved_style)?
        } else {
            // 5. Other widgets render their content at the inner size,
            // then get their chrome.
            let inner_context = self
                .chrome_applier
                .compute_inner_context(&styled_context, &resolved_style);
            let lines = widget.render(&inner_context)?;
            self.chrome_applier
                .apply(lines, context.get_columns(), &resolved_style, widget)
        };

        // No line may be wider than the columns: this catches widget bugs
        // at the source, not in the ScreenWriter where the widget is
        // unknown. Image lines are excluded: their width is meaningless.
        let available_columns = context.get_columns();
        for (i, line) in lines.iter().enumerate() {
            if line.is_empty() || AnsiUtils::contains_image(line) {
                continue;
            }

            let line_width = width(line);
            if line_width > available_columns {
                let preview: String = mb_scrub(&AnsiUtils::strip_ansi_codes(line))
                    .chars()
                    .take(100)
                    .collect();
                let line_number = i64::try_from(i).unwrap_or(i64::MAX);
                return Err(Exception::Render(RenderException::new(
                    format!(
                        "Widget \"{}\" rendered line {line_number} with width {line_width}, exceeding the available {available_columns} columns.\nLine preview: \"{preview}\".",
                        widget.base().class()
                    ),
                    line_number,
                    line_width,
                    available_columns,
                )));
            }
        }

        widget
            .base()
            .set_render_cache(lines.clone(), cache_columns, cache_rows);
        self.position_tracker.borrow_mut().mark_rendered(widget);

        Ok(lines)
    }

    fn resolve_style(&self, widget: &WidgetRef) -> Rc<Style> {
        self.style_sheet
            .borrow()
            .resolve(&**widget, self.current_columns.get())
    }

    fn measure_intrinsic_width(
        &self,
        widget: &WidgetRef,
        max_columns: i64,
        rows: i64,
    ) -> Result<i64> {
        let resolved_style = self.resolve_style(widget);

        // The widget's own max columns.
        let max_columns = match resolved_style.get_max_columns() {
            Some(style_max_columns) => max_columns.min(style_max_columns),
            None => max_columns,
        };

        // The chrome: border and padding.
        let (inner_columns, _) =
            self.chrome_applier
                .compute_inner_dimensions(max_columns, rows, &resolved_style);

        let content_width = if let Some(container) = widget.as_container() {
            // A container measures its visible children.
            let children: Vec<WidgetRef> = container
                .all()
                .into_iter()
                .filter(|child| self.resolve_style(child).get_hidden() != Some(true))
                .collect();
            let direction = resolved_style
                .get_direction()
                .unwrap_or(Direction::Vertical);
            let gap = resolved_style.get_gap().unwrap_or(0);

            if direction == Direction::Horizontal {
                // The children's widths and the gaps.
                let mut total_width = gap * (count_widgets(&children) - 1).max(0);
                for child in &children {
                    total_width += self.measure_intrinsic_width(child, inner_columns, rows)?;
                }
                total_width
            } else {
                // The widest child.
                let mut content_width = 0;
                for child in &children {
                    content_width = content_width.max(self.measure_intrinsic_width(
                        child,
                        inner_columns,
                        rows,
                    )?);
                }
                content_width
            }
        } else {
            // A leaf widget's widest line at the inner size.
            let inner_context = self.chrome_applier.compute_inner_context(
                &RenderContext::with(
                    max_columns,
                    rows,
                    None,
                    Some(Rc::clone(&self.font_registry)),
                    false,
                )
                .with_style(Rc::clone(&resolved_style)),
                &resolved_style,
            );
            widget.before_render();
            let content_lines = widget.render(&inner_context)?;
            widget.base().clear_render_cache();

            content_lines
                .iter()
                .map(|line| width(line))
                .max()
                .unwrap_or(0)
        };

        let chrome_width = max_columns - inner_columns;

        Ok((content_width + chrome_width).max(1).min(max_columns))
    }
}

/// The number of widgets, as an int.
fn count_widgets(widgets: &[WidgetRef]) -> i64 {
    i64::try_from(widgets.len()).unwrap_or(i64::MAX)
}
