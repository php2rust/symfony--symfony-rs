//! `Symfony\Component\Tui\Render\LayoutEngine`: lays out a container's
//! children, stacked vertically (with fill children sharing the rows
//! left) or side by side (with flex weights), and tracks their positions.
//!
//! Upstream: symfony/tui Render/LayoutEngine.php
#![expect(
    clippy::disallowed_types,
    reason = "the engine shares the renderer, its position tracker and the fonts with the renderer that owns it"
)]
#![expect(
    clippy::similar_names,
    reason = "rows and columns side by side, as upstream names them"
)]
#![expect(clippy::unused_self, reason = "upstream's public instance methods")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

use super::line_buffer_interface::line_count as count;
use super::{
    ArrayLineBuffer, ConcatenatedLineBuffer, LineBufferInterface, PositionTracker, RenderContext,
    SharedLineBuffer, WidgetRect, WidgetRendererInterface,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::style::{Align, Direction, VerticalAlign};
use crate::widget::figlet::FontRegistry;
use crate::widget::{VerticallyExpandableInterface, WidgetRef};

/// The visible width of a line, as an int.
fn width(line: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(line)).unwrap_or(i64::MAX)
}

/// `str_repeat(' ', $count)`.
fn spaces(count: i64) -> Vec<u8> {
    vec![b' '; usize::try_from(count).unwrap_or(0)]
}

/// `(int) floor($a / $b)`; a zero divisor, which PHP throws on, gives 0.
fn floor_div(a: i64, b: i64) -> i64 {
    if b == 0 {
        return 0;
    }
    let quotient = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) {
        quotient - 1
    } else {
        quotient
    }
}

/// `LayoutEngine`.
pub struct LayoutEngine {
    widget_renderer: Weak<dyn WidgetRendererInterface>,
    position_tracker: Rc<RefCell<PositionTracker>>,
    font_registry: Rc<FontRegistry>,
}

impl LayoutEngine {
    /// `new LayoutEngine($widgetRenderer, $positionTracker, $fontRegistry)`.
    #[must_use]
    pub const fn new(
        widget_renderer: Weak<dyn WidgetRendererInterface>,
        position_tracker: Rc<RefCell<PositionTracker>>,
        font_registry: Rc<FontRegistry>,
    ) -> Self {
        Self {
            widget_renderer,
            position_tracker,
            font_registry,
        }
    }

    /// Lay out the children in the direction, `gap` rows or columns
    /// apart; `gap_line` is the styled line of a vertical gap and
    /// `vertical_align` the cross-axis alignment of a horizontal layout.
    ///
    /// # Errors
    ///
    /// What the children's renders throw.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    pub fn layout(
        &self,
        children: &[WidgetRef],
        columns: i64,
        rows: i64,
        gap: i64,
        direction: Direction,
        gap_line: Option<Vec<u8>>,
        vertical_align: Option<VerticalAlign>,
    ) -> Result<SharedLineBuffer> {
        if direction == Direction::Horizontal {
            return self.layout_horizontal(children, columns, rows, gap, vertical_align);
        }

        self.layout_vertical(children, columns, rows, gap, gap_line)
    }

    /// The offset that aligns the lines horizontally in `columns`.
    #[must_use]
    pub fn compute_align_offset(
        &self,
        lines: &dyn LineBufferInterface,
        columns: i64,
        align: Align,
    ) -> i64 {
        let available_space = (columns - lines.get_max_visible_width()).max(0);

        match align {
            Align::Center => available_space >> 1,
            Align::Right => available_space,
            Align::Left => 0,
        }
    }

    /// The offset that aligns `content_rows` vertically in `available_rows`.
    #[must_use]
    pub fn compute_vertical_align_offset(
        &self,
        content_rows: i64,
        available_rows: i64,
        vertical_align: VerticalAlign,
    ) -> i64 {
        let space = (available_rows - content_rows).max(0);

        match vertical_align {
            VerticalAlign::Top => 0,
            VerticalAlign::Center => space >> 1,
            VerticalAlign::Bottom => space,
        }
    }

    /// The lines shifted right by `offset` columns.
    #[must_use]
    pub fn shift_lines(&self, lines: &dyn LineBufferInterface, offset: i64) -> SharedLineBuffer {
        let prefix = spaces(offset);
        ArrayLineBuffer::shared(
            lines
                .iter()
                .map(|line| [prefix.as_slice(), line].concat())
                .collect(),
        )
    }

    fn renderer(&self) -> Option<Rc<dyn WidgetRendererInterface>> {
        self.widget_renderer.upgrade()
    }

    fn context(&self, columns: i64, rows: i64) -> RenderContext {
        RenderContext::with(
            columns,
            rows,
            None,
            Some(Rc::clone(&self.font_registry)),
            false,
        )
    }

    #[expect(clippy::too_many_lines, reason = "upstream's two passes in one method")]
    fn layout_vertical(
        &self,
        children: &[WidgetRef],
        columns: i64,
        rows: i64,
        gap: i64,
        gap_line: Option<Vec<u8>>,
    ) -> Result<SharedLineBuffer> {
        let Some(renderer) = self.renderer() else {
            return Ok(ArrayLineBuffer::shared(Vec::new()));
        };
        if children.is_empty() {
            return Ok(ArrayLineBuffer::shared(Vec::new()));
        }

        let mut segments: Vec<SharedLineBuffer> = Vec::new();
        let mut line_count = 0;
        let gap_line = gap_line.unwrap_or_else(|| spaces(columns.max(1)));
        let gap_lines = ArrayLineBuffer::filled(gap, &gap_line);
        let mut first = true;

        let child_count = i64::try_from(children.len()).unwrap_or(i64::MAX);
        let total_gap_rows = gap * (child_count - 1).max(0);
        let mut remaining_rows = rows - total_gap_rows;

        // First pass: find the fill children and measure the others, with
        // position tracking suppressed, since each child's final row is
        // not known yet.
        let mut fill_children: HashSet<usize> = HashSet::new();
        let mut non_fill_renders: HashMap<usize, SharedLineBuffer> = HashMap::new();
        let mut non_fill_cache_hits: HashMap<usize, bool> = HashMap::new();
        let saved_stack = self.position_tracker.borrow_mut().suppress_stack();
        for (index, child) in children.iter().enumerate() {
            if child
                .as_vertically_expandable()
                .is_some_and(VerticallyExpandableInterface::is_vertically_expanded)
            {
                fill_children.insert(index);
            } else {
                let context = self.context(columns, rows);
                let revision = child.base().get_render_revision();
                let had_cached_render = child.base().get_render_cache(columns, rows).is_some();
                let child_lines = renderer.render_widget_lines(child, &context)?;
                remaining_rows -= count(&*child_lines);
                non_fill_cache_hits.insert(
                    index,
                    had_cached_render && revision == child.base().get_render_revision(),
                );
                non_fill_renders.insert(index, child_lines);
            }
        }
        self.position_tracker
            .borrow_mut()
            .restore_stack(saved_stack);

        // The rows of the fill children: the remainder goes to the first.
        let fill_count = i64::try_from(fill_children.len()).unwrap_or(i64::MAX);
        let base_fill_rows = if fill_count > 0 {
            (remaining_rows.max(0) / fill_count).max(1)
        } else {
            0
        };
        let extra_rows = if fill_count > 0 {
            remaining_rows.max(0) % fill_count
        } else {
            0
        };

        // Second pass: render every child in order, with its position.
        let mut fill_index = 0;
        let has_position_stack = self.position_tracker.borrow().is_active();
        for (index, child) in children.iter().enumerate() {
            let is_fill = fill_children.contains(&index);
            let context;
            let mut child_lines;
            let cache_hit;
            if is_fill {
                let child_fill_rows = base_fill_rows + i64::from(fill_index < extra_rows);
                fill_index += 1;

                // The gap before this child, so the line count is right
                // for its position.
                if !first && gap_lines.count() > 0 {
                    segments.push(Rc::clone(&gap_lines));
                    line_count += count(&*gap_lines);
                }

                context = self.context(columns, child_fill_rows);
                let revision = child.base().get_render_revision();
                let had_cached_render = child
                    .base()
                    .get_render_cache(columns, child_fill_rows)
                    .is_some();

                // The child's absolute position, for its descendants.
                if has_position_stack {
                    let (parent_row, parent_col) = self.position_tracker.borrow().current_offset();
                    self.position_tracker
                        .borrow_mut()
                        .push(parent_row + line_count, parent_col);
                }

                let rendered = renderer.render_widget_lines(child, &context);
                if has_position_stack {
                    self.position_tracker.borrow_mut().pop();
                }
                let rendered = rendered?;
                cache_hit = had_cached_render && revision == child.base().get_render_revision();

                // A fill child fills its rows.
                let missing_rows = child_fill_rows - count(&*rendered);
                child_lines = if missing_rows > 0 {
                    ConcatenatedLineBuffer::shared([
                        rendered,
                        ArrayLineBuffer::filled(missing_rows, b""),
                    ])
                } else {
                    rendered
                };
            } else {
                context = self.context(columns, rows);
                child_lines = match non_fill_renders.remove(&index) {
                    Some(child_lines) => child_lines,
                    None => renderer.render_widget_lines(child, &context)?,
                };
                cache_hit = non_fill_cache_hits.get(&index).copied().unwrap_or(false);

                // No gap for a child that renders nothing.
                if child_lines.count() == 0 {
                    if has_position_stack {
                        self.position_tracker.borrow_mut().remove_widget_rect(child);
                    }
                    continue;
                }

                if !first && gap_lines.count() > 0 {
                    segments.push(Rc::clone(&gap_lines));
                    line_count += count(&*gap_lines);
                }
            }

            if has_position_stack {
                let (parent_row, parent_col) = self.position_tracker.borrow().current_offset();
                let child_row = parent_row + line_count;
                let child_col = parent_col;
                let rect = WidgetRect::new(child_row, child_col, columns, count(&*child_lines));

                let mut positions_tracked = is_fill && !cache_hit;
                let is_parent = child.as_parent().is_some();
                if cache_hit && is_parent {
                    positions_tracked =
                        self.position_tracker.borrow_mut().move_subtree(child, rect);
                }
                self.position_tracker
                    .borrow_mut()
                    .set_widget_rect(child, rect);

                if is_parent && !positions_tracked {
                    // Clear the cache so the render walks the subtree and
                    // records the descendants' positions.
                    child.base().clear_render_cache();
                    self.position_tracker
                        .borrow_mut()
                        .push(child_row, child_col);
                    let rendered = renderer.render_widget_lines(child, &context);
                    self.position_tracker.borrow_mut().pop();
                    child_lines = rendered?;
                    let rect = WidgetRect::new(child_row, child_col, columns, count(&*child_lines));
                    self.position_tracker
                        .borrow_mut()
                        .set_widget_rect(child, rect);
                }
            }

            line_count += count(&*child_lines);
            segments.push(child_lines);
            first = false;
        }

        Ok(ConcatenatedLineBuffer::shared(segments))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's method, rendering and positioning in one"
    )]
    fn layout_horizontal(
        &self,
        children: &[WidgetRef],
        columns: i64,
        rows: i64,
        gap: i64,
        vertical_align: Option<VerticalAlign>,
    ) -> Result<SharedLineBuffer> {
        let Some(renderer) = self.renderer() else {
            return Ok(ArrayLineBuffer::shared(Vec::new()));
        };
        if children.is_empty() {
            return Ok(ArrayLineBuffer::shared(Vec::new()));
        }

        // With more children than columns (gaps included), only the first
        // that fit are rendered, each at least 1 column wide:
        // floor((columns + gap) / (1 + gap)).
        let max_children = floor_div(columns + gap, 1 + gap).max(1);
        let max_children = usize::try_from(max_children).unwrap_or(usize::MAX);
        let (children, dropped) = children.split_at(children.len().min(max_children));
        if self.position_tracker.borrow().is_active() {
            for child in dropped {
                self.position_tracker.borrow_mut().remove_widget_rect(child);
            }
        }
        let child_count = i64::try_from(children.len()).unwrap_or(i64::MAX);

        let gap_columns = gap * (child_count - 1).max(0);
        let available_columns = (columns - gap_columns).max(1);

        let flex_values: Vec<Option<i64>> = children
            .iter()
            .map(|child| renderer.resolve_style(child).get_flex())
            .collect();
        let any_flex_set = flex_values.iter().any(Option::is_some);

        let child_column_counts = self.compute_flex_column_widths(
            &*renderer,
            children,
            &flex_values,
            any_flex_set,
            available_columns,
            rows,
        )?;

        let mut child_renders: Vec<SharedLineBuffer> = Vec::new();
        let mut child_contexts = Vec::new();
        let mut cache_hits = Vec::new();
        let mut max_rows = 0;
        let has_position_stack = self.position_tracker.borrow().is_active();
        let mut col_offset = 0;

        for (index, child) in children.iter().enumerate() {
            let child_columns = child_column_counts[index];

            // The child's absolute position, for its descendants.
            if has_position_stack {
                let (row, col) = self.position_tracker.borrow().current_offset();
                self.position_tracker
                    .borrow_mut()
                    .push(row, col + col_offset);
            }

            let context = self.context(child_columns, rows);
            let revision = child.base().get_render_revision();
            let had_cached_render = child.base().get_render_cache(child_columns, rows).is_some();
            let rendered = renderer.render_widget_lines(child, &context);
            if has_position_stack {
                self.position_tracker.borrow_mut().pop();
            }
            let child_lines = rendered?;
            cache_hits.push(had_cached_render && revision == child.base().get_render_revision());
            child_contexts.push(context);
            max_rows = max_rows.max(count(&*child_lines));
            child_renders.push(child_lines);

            col_offset += child_columns + gap;
        }

        if max_rows == 0 {
            if has_position_stack {
                for child in children {
                    self.position_tracker.borrow_mut().remove_widget_rect(child);
                }
            }

            return Ok(ArrayLineBuffer::shared(Vec::new()));
        }

        // Each child's vertical offset, for the cross-axis alignment
        // (CSS align-items on a flex row).
        let child_offsets: Vec<i64> = child_renders
            .iter()
            .map(|lines| match vertical_align {
                Some(VerticalAlign::Center) => (max_rows - count(&**lines)) >> 1,
                Some(VerticalAlign::Bottom) => max_rows - count(&**lines),
                _ => 0,
            })
            .collect();

        if has_position_stack {
            let (row, col) = self.position_tracker.borrow().current_offset();
            let mut col_offset = 0;
            for (index, child) in children.iter().enumerate() {
                let child_row = row + child_offsets[index];
                let child_col = col + col_offset;
                let rect = WidgetRect::new(
                    child_row,
                    child_col,
                    child_column_counts[index],
                    count(&*child_renders[index]),
                );

                if child.as_parent().is_some() {
                    let positions_tracked = if cache_hits[index] {
                        // A cached child was not walked: its descendants
                        // keep last frame's rects, moved as a block.
                        self.position_tracker.borrow_mut().move_subtree(child, rect)
                    } else {
                        // They were tracked during the render, before the
                        // cross-axis offset was known.
                        self.position_tracker.borrow_mut().shift_content_positions(
                            std::slice::from_ref(child),
                            0,
                            child_offsets[index],
                        );
                        true
                    };

                    if !positions_tracked {
                        child.base().clear_render_cache();
                        self.position_tracker
                            .borrow_mut()
                            .push(child_row, child_col);
                        let rendered = renderer.render_widget_lines(child, &child_contexts[index]);
                        self.position_tracker.borrow_mut().pop();
                        rendered?;
                    }
                }

                self.position_tracker
                    .borrow_mut()
                    .set_widget_rect(child, rect);
                col_offset += child_column_counts[index] + gap;
            }
        }

        let gap_spaces = spaces(gap);
        let mut lines = Vec::new();
        for row in 0..max_rows {
            let mut line_parts = Vec::new();
            for (index, child_lines) in child_renders.iter().enumerate() {
                let child_row = row - child_offsets[index];
                let mut line = if child_row >= 0 && child_row < count(&**child_lines) {
                    child_lines.get_line(child_row)?.to_vec()
                } else {
                    Vec::new()
                };
                let visible_len = width(&line);
                let cols = child_column_counts[index];
                if visible_len > cols {
                    line = AnsiUtils::truncate_to_width(&line, cols, b"", false);
                } else if visible_len < cols {
                    line.extend_from_slice(&spaces(cols - visible_len));
                }
                line_parts.push(line);
            }
            lines.push(line_parts.join(gap_spaces.as_slice()));
        }

        Ok(ArrayLineBuffer::shared(lines))
    }

    /// The columns of each child: equal shares without flex values;
    /// otherwise the intrinsic width of `flex: 0` children and the rest
    /// shared by weight (a child without flex weighs 1).
    fn compute_flex_column_widths(
        &self,
        renderer: &dyn WidgetRendererInterface,
        children: &[WidgetRef],
        flex_values: &[Option<i64>],
        any_flex_set: bool,
        available_columns: i64,
        rows: i64,
    ) -> Result<Vec<i64>> {
        let child_count = i64::try_from(children.len()).unwrap_or(i64::MAX);

        // No flex set: equal shares.
        if !any_flex_set {
            let base_columns = available_columns / child_count;
            let extra = available_columns % child_count;
            return Ok((0..child_count)
                .map(|index| (base_columns + i64::from(index < extra)).max(1))
                .collect());
        }

        // First pass: measure the intrinsic-width children (flex: 0) and
        // collect the flex weights, with tracking suppressed.
        let mut intrinsic_widths: Vec<Option<i64>> = vec![None; children.len()];
        let mut flex_weights: Vec<Option<i64>> = vec![None; children.len()];
        let mut total_flex_weight = 0;
        let mut used_columns = 0;
        let saved_stack = self.position_tracker.borrow_mut().suppress_stack();
        for (index, child) in children.iter().enumerate() {
            match flex_values[index] {
                Some(0) => {
                    // renderWidget() would pad lines to the full width.
                    let measured =
                        renderer.measure_intrinsic_width(child, available_columns, rows)?;
                    intrinsic_widths[index] = Some(measured);
                    used_columns += measured;
                }
                Some(flex) if flex > 0 => {
                    flex_weights[index] = Some(flex);
                    total_flex_weight += flex;
                }
                _ => {
                    // No flex when siblings have one: flex 1.
                    flex_weights[index] = Some(1);
                    total_flex_weight += 1;
                }
            }
        }
        self.position_tracker
            .borrow_mut()
            .restore_stack(saved_stack);

        // Intrinsic children measured on their own can add up to more
        // than the row: clamp them to what leaves each flex sibling a
        // column.
        let flex_count = i64::try_from(flex_weights.iter().flatten().count()).unwrap_or(i64::MAX);
        let intrinsic_budget = available_columns - flex_count;
        let intrinsic_sum: i64 = intrinsic_widths.iter().flatten().sum();
        if intrinsic_widths.iter().any(Option::is_some) && intrinsic_sum > intrinsic_budget {
            shrink_to_fit(&mut intrinsic_widths, intrinsic_budget);
            used_columns = intrinsic_widths.iter().flatten().sum();
        }

        // Second pass: share the columns left among the flex children.
        let remaining_columns = (available_columns - used_columns).max(0);
        let mut result = Vec::with_capacity(children.len());
        let mut flex_allocated = 0;
        let mut flex_columns_used = 0;
        for index in 0..children.len() {
            if let Some(intrinsic) = intrinsic_widths[index] {
                result.push(intrinsic);
            } else if let Some(weight) = flex_weights[index] {
                let allocated = if total_flex_weight > 0 && remaining_columns > 0 {
                    flex_allocated += 1;
                    if flex_allocated == flex_count {
                        // The last flex child takes what is left.
                        remaining_columns - flex_columns_used
                    } else {
                        let allocated = floor_div(remaining_columns * weight, total_flex_weight);
                        // Each flex child still to come keeps a column.
                        allocated.min(
                            remaining_columns - flex_columns_used - (flex_count - flex_allocated),
                        )
                    }
                } else {
                    0
                };
                let columns = allocated.max(1);
                result.push(columns);
                flex_columns_used += columns;
            }
        }

        Ok(result)
    }
}

/// Scale the widths down to the budget, each at least 1 column, carrying
/// the fraction each loses over to the next.
fn shrink_to_fit(widths: &mut [Option<i64>], budget: i64) {
    let total: i64 = widths.iter().flatten().sum();
    let entries = i64::try_from(widths.iter().flatten().count()).unwrap_or(i64::MAX);
    // Every child has at least one column.
    let budget = entries.max(budget);

    let mut used = 0;
    let mut carry = 0;
    for width in widths.iter_mut().flatten() {
        carry += *width * budget;
        let share = carry / total;
        carry -= share * total;
        *width = share.max(1);
        used += *width;
    }

    // The carry only overshoots by the entries raised to 1.
    while used > budget {
        let mut widest: Option<usize> = None;
        for (index, width) in widths.iter().enumerate() {
            if let Some(width) = *width
                && width > 1
                && widest.is_none_or(|widest| widths[widest].is_some_and(|w| width > w))
            {
                widest = Some(index);
            }
        }
        let Some(widest) = widest else {
            break;
        };
        if let Some(width) = &mut widths[widest] {
            *width -= 1;
        }
        used -= 1;
    }
}
