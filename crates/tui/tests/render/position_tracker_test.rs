//! Upstream: symfony/tui Tests/Render/PositionTrackerTest.php

use php2rs_rustfony_tui::render::{PositionTracker, WidgetRect};
use php2rs_rustfony_tui::widget::{ContainerWidget, TextWidget, WidgetRef};

// ---------------------------------------------------------------
// Widget position tracking
// ---------------------------------------------------------------

#[test]
fn testGetWidgetRectReturnsNullForUntracked() {
    let tracker = PositionTracker::new();
    let widget: WidgetRef = TextWidget::new("hello");

    assert_eq!(None, tracker.get_widget_rect(&widget));
}

#[test]
fn testSetAndGetWidgetRect() {
    let mut tracker = PositionTracker::new();
    let widget: WidgetRef = TextWidget::new("hello");
    let rect = WidgetRect::new(5, 10, 20, 3);

    tracker.set_widget_rect(&widget, rect);

    assert_eq!(Some(rect), tracker.get_widget_rect(&widget));
}

#[test]
fn testResetPreservesTrackedWidgets() {
    let mut tracker = PositionTracker::new();
    let widget: WidgetRef = TextWidget::new("hello");
    tracker.set_widget_rect(&widget, WidgetRect::new(0, 0, 10, 1));

    tracker.reset();

    // Positions are preserved across reset() so that cached subtrees
    // (which skip re-rendering) keep their tracked rects.
    assert!(tracker.get_widget_rect(&widget).is_some());
}

// ---------------------------------------------------------------
// Position stack
// ---------------------------------------------------------------

#[test]
fn testPushAndCurrentOffset() {
    let mut tracker = PositionTracker::new();
    tracker.reset();
    tracker.push(5, 10);

    assert_eq!((5, 10), tracker.current_offset());
}

#[test]
fn testPopRestoresPreviousOffset() {
    let mut tracker = PositionTracker::new();
    tracker.reset();
    tracker.push(5, 10);
    tracker.push(15, 20);

    tracker.pop();

    assert_eq!((5, 10), tracker.current_offset());
}

#[test]
fn testPopDoesNotRemoveLastEntry() {
    let mut tracker = PositionTracker::new();
    tracker.reset();

    // Pop on single-entry stack should be a no-op
    tracker.pop();

    assert!(tracker.is_active());
    assert_eq!((0, 0), tracker.current_offset());
}

// ---------------------------------------------------------------
// Suppress and restore stack
// ---------------------------------------------------------------

#[test]
fn testSuppressAndRestoreStack() {
    let mut tracker = PositionTracker::new();
    tracker.reset();
    tracker.push(3, 7);

    let saved = tracker.suppress_stack();

    assert!(!tracker.is_active());

    tracker.restore_stack(saved);

    assert!(tracker.is_active());
    assert_eq!((3, 7), tracker.current_offset());
}

// ---------------------------------------------------------------
// shiftContentPositions
// ---------------------------------------------------------------

#[test]
fn testShiftContentPositionsShiftsChildrenAndTheirDescendants() {
    let mut tracker = PositionTracker::new();
    let outsider: WidgetRef = TextWidget::new("outsider");
    let child = ContainerWidget::new();
    let leaf: WidgetRef = TextWidget::new("leaf");
    child.add(leaf.clone());
    let child: WidgetRef = child;

    tracker.set_widget_rect(&outsider, WidgetRect::new(0, 0, 10, 1));
    tracker.set_widget_rect(&child, WidgetRect::new(2, 3, 10, 1));
    tracker.set_widget_rect(&leaf, WidgetRect::new(2, 3, 10, 1));

    tracker.shift_content_positions(std::slice::from_ref(&child), 5, 10);

    let outsider_rect = tracker.get_widget_rect(&outsider).unwrap();
    assert_eq!((0, 0), (outsider_rect.row, outsider_rect.col));
    let child_rect = tracker.get_widget_rect(&child).unwrap();
    assert_eq!((12, 8), (child_rect.row, child_rect.col));
    let leaf_rect = tracker.get_widget_rect(&leaf).unwrap();
    assert_eq!((12, 8), (leaf_rect.row, leaf_rect.col));
}

#[test]
fn testShiftContentPositionsWithoutOffsetIsNoop() {
    let mut tracker = PositionTracker::new();
    let widget: WidgetRef = TextWidget::new("a");
    tracker.set_widget_rect(&widget, WidgetRect::new(2, 3, 10, 1));

    tracker.shift_content_positions(std::slice::from_ref(&widget), 0, 0);

    let rect = tracker.get_widget_rect(&widget).unwrap();
    assert_eq!((2, 3), (rect.row, rect.col));
}

#[test]
fn testMoveSubtreeShiftsTrackedDescendants() {
    let mut tracker = PositionTracker::new();
    let root = ContainerWidget::new();
    let inner = ContainerWidget::new();
    let leaf: WidgetRef = TextWidget::new("leaf");
    inner.add(leaf.clone());
    let inner: WidgetRef = inner;
    root.add(inner.clone());
    let root: WidgetRef = root;

    tracker.set_widget_rect(&root, WidgetRect::new(1, 2, 20, 4));
    tracker.set_widget_rect(&inner, WidgetRect::new(2, 3, 18, 2));
    tracker.set_widget_rect(&leaf, WidgetRect::new(3, 4, 16, 1));

    assert!(tracker.move_subtree(&root, WidgetRect::new(5, 7, 20, 4)));

    let root_rect = tracker.get_widget_rect(&root).unwrap();
    assert_eq!(
        (5, 7, 20, 4),
        (
            root_rect.row,
            root_rect.col,
            root_rect.columns,
            root_rect.rows
        )
    );
    let inner_rect = tracker.get_widget_rect(&inner).unwrap();
    assert_eq!(
        (6, 8, 18, 2),
        (
            inner_rect.row,
            inner_rect.col,
            inner_rect.columns,
            inner_rect.rows
        )
    );
    let leaf_rect = tracker.get_widget_rect(&leaf).unwrap();
    assert_eq!(
        (7, 9, 16, 1),
        (
            leaf_rect.row,
            leaf_rect.col,
            leaf_rect.columns,
            leaf_rect.rows
        )
    );
}

#[test]
fn testMoveUntrackedSubtreeReturnsFalse() {
    let mut tracker = PositionTracker::new();
    let root: WidgetRef = ContainerWidget::new();

    assert!(!tracker.move_subtree(&root, WidgetRect::new(5, 7, 20, 4)));
}
