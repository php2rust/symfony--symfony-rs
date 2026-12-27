//! `Symfony\Component\Tui\Render\PositionTracker`: the absolute position
//! of each rendered widget, tracked while the layout engine walks the
//! tree.
//!
//! Upstream keys the positions by widget in a `\WeakMap`. Here they are
//! keyed by the widget's address, with a weak reference that keeps the
//! address from being reused while the entry lives; entries of dropped
//! widgets are pruned on `reset()`.
//!
//! Upstream: symfony/tui Render/PositionTracker.php
#![expect(
    clippy::disallowed_types,
    reason = "the weak references stand for the \\WeakMap's keys"
)]

use std::collections::HashMap;
use std::rc::{Rc, Weak};

use super::WidgetRect;
use crate::widget::{ParentInterface, Widget, WidgetRef};

/// A widget's address: the key of the maps.
fn key(widget: &WidgetRef) -> usize {
    Rc::as_ptr(widget).cast::<()>().addr()
}

/// `PositionTracker`.
#[derive(Default)]
pub struct PositionTracker {
    widget_positions: HashMap<usize, (Weak<dyn Widget>, WidgetRect)>,
    /// The absolute offsets of the content areas being laid out; empty
    /// while tracking is suppressed.
    position_stack: Vec<(i64, i64)>,
    /// The widgets rendered while tracking was suppressed: their
    /// descendants' positions are not known.
    untracked: HashMap<usize, Weak<dyn Widget>>,
}

impl PositionTracker {
    /// `new PositionTracker()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that a widget was rendered, with tracking on or off.
    pub fn mark_rendered(&mut self, widget: &WidgetRef) {
        if self.is_active() {
            self.untracked.remove(&key(widget));
        } else {
            self.untracked.insert(key(widget), Rc::downgrade(widget));
        }
    }

    /// Start a new frame: the stack holds the origin.
    pub fn reset(&mut self) {
        self.position_stack = vec![(0, 0)];
        self.widget_positions
            .retain(|_, (widget, _)| widget.strong_count() > 0);
        self.untracked.retain(|_, widget| widget.strong_count() > 0);
    }

    /// The position of a widget, if it was rendered.
    #[must_use]
    pub fn get_widget_rect(&self, widget: &WidgetRef) -> Option<WidgetRect> {
        self.widget_positions
            .get(&key(widget))
            .filter(|(weak, _)| weak.strong_count() > 0)
            .map(|&(_, rect)| rect)
    }

    /// `setWidgetRect()`.
    pub fn set_widget_rect(&mut self, widget: &WidgetRef, rect: WidgetRect) {
        self.widget_positions
            .insert(key(widget), (Rc::downgrade(widget), rect));
    }

    /// Forget the position of a widget and of its descendants, as they
    /// are not drawn anymore.
    pub fn remove_widget_rect(&mut self, widget: &WidgetRef) {
        self.widget_positions.remove(&key(widget));

        for child in widget.as_parent().map_or_default(ParentInterface::all) {
            self.remove_widget_rect(&child);
        }
    }

    /// Move a widget whose subtree was not walked (a cache hit) to a new
    /// rect, shifting its descendants by as much; false when its
    /// descendants' positions are not known.
    pub fn move_subtree(&mut self, widget: &WidgetRef, rect: WidgetRect) -> bool {
        let Some(previous) = self.get_widget_rect(widget) else {
            return false;
        };
        if self.untracked.contains_key(&key(widget)) {
            return false;
        }

        let row_offset = rect.row - previous.row;
        let col_offset = rect.col - previous.col;
        if row_offset != 0 || col_offset != 0 {
            self.shift_subtree(widget, row_offset, col_offset);
        }
        self.set_widget_rect(widget, rect);

        true
    }

    /// `isActive()`: whether tracking is on.
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.position_stack.is_empty()
    }

    /// The absolute offset of the content area being laid out.
    #[must_use]
    pub fn current_offset(&self) -> (i64, i64) {
        self.position_stack.last().copied().unwrap_or_default()
    }

    /// `push()`.
    pub fn push(&mut self, row: i64, col: i64) {
        self.position_stack.push((row, col));
    }

    /// `pop()`: the origin stays.
    pub fn pop(&mut self) {
        if self.position_stack.len() > 1 {
            self.position_stack.pop();
        }
    }

    /// Turn tracking off; the stack to restore.
    pub fn suppress_stack(&mut self) -> Vec<(i64, i64)> {
        std::mem::take(&mut self.position_stack)
    }

    /// `restoreStack()`.
    pub fn restore_stack(&mut self, stack: Vec<(i64, i64)>) {
        self.position_stack = stack;
    }

    /// Shift the positions of the children's subtrees.
    pub fn shift_content_positions(
        &mut self,
        children: &[WidgetRef],
        col_offset: i64,
        row_offset: i64,
    ) {
        if col_offset == 0 && row_offset == 0 {
            return;
        }

        for child in children {
            self.shift_subtree(child, row_offset, col_offset);
        }
    }

    fn shift_subtree(&mut self, widget: &WidgetRef, row_offset: i64, col_offset: i64) {
        if let Some(rect) = self.get_widget_rect(widget) {
            self.set_widget_rect(
                widget,
                WidgetRect::new(
                    rect.row + row_offset,
                    rect.col + col_offset,
                    rect.columns,
                    rect.rows,
                ),
            );
        }

        let Some(children) = widget.as_parent().map(ParentInterface::all) else {
            return;
        };
        for child in &children {
            self.shift_subtree(child, row_offset, col_offset);
        }
    }
}
