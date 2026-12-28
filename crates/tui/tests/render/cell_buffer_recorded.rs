//! `CellBuffer` against the cases recorded from PHP 8.4.27 (see
//! `oracle/recorders/tui_cell_buffer.php`): every escape form, SGR codes up
//! to overflowing numbers, wide, combining and zero-width characters,
//! invalid UTF-8, offsets past the edges and transparent writes.
//!
//! Upstream: none

use php2rs_rustfony_tui::render::{CellBuffer, CursorPosition};
use serde_json::Value;

use crate::support::{recorded as bytes, show};

fn int(value: &Value) -> i64 {
    value.as_i64().expect("an int")
}

#[test]
fn recordedWrites() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../data/cell_buffer.json")).expect("valid JSON");
    assert_ne!(0, cases.len());

    let mut failures = Vec::new();
    for case in &cases {
        let mut buffer =
            CellBuffer::new(int(&case["width"]), int(&case["height"])).expect("valid dimensions");
        for write in case["writes"].as_array().expect("writes") {
            let lines: Vec<Vec<u8>> = write[0]
                .as_array()
                .expect("lines")
                .iter()
                .map(bytes)
                .collect();
            buffer.write_ansi_lines(
                &lines,
                int(&write[1]),
                int(&write[2]),
                write[3].as_bool().expect("a bool"),
            );
        }

        let lines: Vec<Vec<u8>> = case["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .map(bytes)
            .collect();
        let cursor = case["cursor"].as_object().map(|cursor| CursorPosition {
            row: usize::try_from(int(&cursor["row"])).expect("a row"),
            col: usize::try_from(int(&cursor["col"])).expect("a col"),
        });
        let actual = buffer.to_lines();
        if actual != lines || buffer.get_cursor_position() != cursor {
            failures.push(format!(
                "{case}\n  got {:?} {:?}",
                actual.iter().map(show).collect::<Vec<_>>(),
                buffer.get_cursor_position()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
