//! Upstream: symfony/tui Tests/Render/WidgetRectTest.php

use php2rs_rustfony_tui::render::{RelativePosition, WidgetRect};
use rstest::rstest;

#[rstest]
// Inside
#[case::top_left_corner(5, 10, true)]
#[case::center(15, 30, true)]
#[case::bottom_right_edge_just_inside(24, 49, true)]
// Outside
#[case::above(4, 20, false)]
#[case::below(25, 20, false)]
#[case::left(10, 9, false)]
#[case::right(10, 50, false)]
#[case::bottom_right_just_outside_row(25, 49, false)]
#[case::bottom_right_just_outside_col(24, 50, false)]
fn testContains(#[case] row: i64, #[case] col: i64, #[case] expected: bool) {
    // Rect at (5, 10) with size 40x20 → covers rows 5..24, cols 10..49
    let rect = WidgetRect::new(5, 10, 40, 20);

    assert_eq!(rect.contains(row, col), expected);
}

#[test]
fn testToRelative() {
    let rect = WidgetRect::new(5, 10, 40, 20);

    assert_eq!(rect.to_relative(5, 10), RelativePosition { row: 0, col: 0 });
    assert_eq!(
        rect.to_relative(15, 30),
        RelativePosition { row: 10, col: 20 }
    );
    assert_eq!(
        rect.to_relative(24, 49),
        RelativePosition { row: 19, col: 39 }
    );
}
