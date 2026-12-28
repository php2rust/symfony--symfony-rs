//! Upstream: symfony/tui Tests/Widget/Editor/EditorViewportTest.php

use php2rs_rustfony_tui::widget::editor::editor_viewport::EditorViewport;

fn numbered_lines(count: usize) -> Vec<Vec<u8>> {
    (0..count)
        .map(|i| format!("Line {i}").into_bytes())
        .collect()
}

#[test]
fn testComputeViewportKeepsCursorVisible() {
    let mut viewport = EditorViewport::new();
    let lines = numbered_lines(50);

    // Cursor at line 20, viewport shows 10 rows
    let result = viewport.compute_viewport(&lines, 20, 10, 80, false, 1);

    assert!(20 >= result.scroll_offset);
    assert!(20 < result.scroll_offset + result.visible_line_count);
}

#[test]
fn testComputeViewportScrollsUpWhenCursorAbove() {
    let mut viewport = EditorViewport::new();
    let lines = numbered_lines(50);

    // First, scroll to line 20
    viewport.compute_viewport(&lines, 20, 10, 80, false, 1);

    // Now cursor goes back to line 0
    let result = viewport.compute_viewport(&lines, 0, 10, 80, false, 1);

    assert_eq!(0, result.scroll_offset);
}

#[test]
fn testTheMinimumLinesAreShownPastTheContentAsFarAsThereIsRoom() {
    assert_eq!(
        4,
        EditorViewport::new()
            .compute_viewport(&[b""], 0, 7, 80, false, 4)
            .visible_line_count
    );
    assert_eq!(
        3,
        EditorViewport::new()
            .compute_viewport(&[b""], 0, 3, 80, false, 4)
            .visible_line_count
    );
    assert_eq!(
        5,
        EditorViewport::new()
            .compute_viewport(&[b"a", b"b", b"c", b"d", b"e"], 0, 7, 80, false, 4)
            .visible_line_count
    );
    // A line that wraps to 3 rows leaves room for 1 empty row only
    assert_eq!(
        2,
        EditorViewport::new()
            .compute_viewport(&["a".repeat(25)], 0, 7, 10, false, 4)
            .visible_line_count
    );
    // Not while lines are cut off below: they are counted as such
    let viewport = EditorViewport::new().compute_viewport(
        &["a".repeat(75), "a".repeat(75)],
        0,
        10,
        10,
        false,
        5,
    );
    assert_eq!(1, viewport.visible_line_count);
    assert_eq!(1, viewport.lines_below);
}

#[test]
fn testComputeViewportExpandedMode() {
    let mut viewport = EditorViewport::new();
    let lines = [b"Line 1", b"Line 2"];

    let result = viewport.compute_viewport(&lines, 0, 20, 80, true, 1);

    // In expanded mode, visibleLineCount should fill available space
    assert_eq!(2, result.visible_line_count);
}

#[test]
fn testComputeViewportReportsLinesAboveAndBelow() {
    let mut viewport = EditorViewport::new();
    let lines = numbered_lines(30);

    let result = viewport.compute_viewport(&lines, 15, 10, 80, false, 1);

    assert!(result.lines_above > 0);
    assert!(result.lines_below > 0);
}

#[test]
fn testReset() {
    let mut viewport = EditorViewport::new();

    let lines = numbered_lines(20);

    // computeViewport with cursor at line 15 will adjust scrollOffset
    viewport.compute_viewport(&lines, 15, 5, 80, false, 0);
    assert!(viewport.get_scroll_offset() > 0);

    viewport.reset();
    assert_eq!(0, viewport.get_scroll_offset());
}
