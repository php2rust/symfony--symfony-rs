//! Upstream: symfony/tui Tests/Render/CompositorTest.php

use php2rs_rustfony_tui::ansi::ansi_utils;
use php2rs_rustfony_tui::render::{Layer, compositor};

fn lines(lines: &[&str]) -> Vec<Vec<u8>> {
    lines.iter().map(|line| line.as_bytes().to_vec()).collect()
}

#[test]
fn testCanvasIsAsWideAsTheWidestBaseLine() {
    let lines_ = compositor::composite(&[Layer::new(["ab", "a longer line here", "abc"])]);

    assert_eq!(
        lines_,
        lines(&[
            "ab                ",
            "a longer line here",
            "abc               "
        ])
    );
}

#[test]
fn testAnExplicitCanvasWidthStillWins() {
    let lines_ = compositor::composite(&[Layer {
        width: Some(4),
        ..Layer::new(["ab", "a longer line here"])
    }]);

    assert_eq!(lines_, lines(&["ab  ", "a lo"]));
}

#[test]
fn testAnOverlayLandsOnTheRowsBelowTheFirst() {
    let lines_ = compositor::composite(&[
        Layer::new(["..", ".................."]),
        Layer {
            row: 1,
            col: 16,
            ..Layer::new(["XX"])
        },
    ]);

    assert_eq!(ansi_utils::visible_width(&lines_[1]), 18);
    assert_eq!(lines_[1], b"................XX");
}

#[test]
fn testAnEmptyBaseComposesToNothing() {
    assert_eq!(
        compositor::composite(&[Layer::new(Vec::<&str>::new())]),
        Vec::<Vec<u8>>::new()
    );
}
