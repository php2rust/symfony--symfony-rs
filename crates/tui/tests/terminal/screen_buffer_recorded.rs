//! `ScreenBuffer` and `ScreenBufferHtmlRenderer` against what PHP 8.4.27
//! with intl made of the same output (`tests/data/screen_buffer.json`,
//! `oracle/recorders/tui_screen_buffer.php`): invalid UTF-8, control
//! characters, cut sequences, erased ranges and the SGR parameters the
//! renderer skips, with the cells in PHP's key order.
//!
//! Upstream: none

use php2rs_rustfony_tui::ansi::ScreenBufferHtmlRenderer;
use php2rs_rustfony_tui::terminal::ScreenBuffer;
use serde_json::Value;

use crate::support::{recorded as bytes, show};

const VECTORS: &str = include_str!("../data/screen_buffer.json");

fn list(value: &Value) -> Vec<Vec<u8>> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(bytes)
        .collect()
}

/// The cells as recorded: `[row, [[column, char, style], ...]]` in key
/// order.
type Cells = Vec<(i64, Vec<(i64, Vec<u8>, Vec<u8>)>)>;

fn recorded_cells(value: &Value) -> Cells {
    value
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            let columns = row[1]
                .as_array()
                .expect("columns")
                .iter()
                .map(|cell| {
                    (
                        cell[0].as_i64().expect("a column"),
                        bytes(&cell[1]),
                        bytes(&cell[2]),
                    )
                })
                .collect();
            (row[0].as_i64().expect("a row"), columns)
        })
        .collect()
}

fn cells(screen: &ScreenBuffer) -> Cells {
    screen
        .get_cells()
        .iter()
        .map(|(&row, columns)| {
            let columns = columns
                .iter()
                .map(|(&col, cell)| (col, cell.char.clone(), cell.style.clone()))
                .collect();
            (row, columns)
        })
        .collect()
}

#[test]
fn recordedScreens() {
    let cases: Value = serde_json::from_str(VECTORS).expect("valid JSON");
    let cases = cases.as_array().expect("a list of cases");
    assert!(cases.len() > 80, "{} cases", cases.len());

    for case in cases {
        let name = case["name"].as_str().expect("a name");
        let width = case["width"].as_i64().expect("a width");
        let height = case["height"].as_i64().expect("a height");
        let mut screen = ScreenBuffer::new(width, height);
        for chunk in list(&case["chunks"]) {
            screen.write(&chunk);
        }

        assert_eq!(list(&case["lines"]), screen.get_lines(), "{name}: lines");
        assert_eq!(
            list(&case["scrollback"]),
            screen.get_scrollback(),
            "{name}: scrollback"
        );
        let actual = screen.get_screen();
        assert_eq!(
            bytes(&case["screen"]),
            actual,
            "{name}: screen: {:?}",
            show(&actual)
        );
        let actual = screen.get_styled_screen();
        assert_eq!(
            bytes(&case["styled"]),
            actual,
            "{name}: styled screen: {:?}",
            show(&actual)
        );
        assert_eq!(
            recorded_cells(&case["cells"]),
            cells(&screen),
            "{name}: cells"
        );
        let actual = ScreenBufferHtmlRenderer::default().convert(&screen);
        assert_eq!(
            bytes(&case["html"]),
            actual,
            "{name}: html: {:?}",
            show(&actual)
        );
    }
}
