//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::disallowed_types,
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, widgets in Rc as the library shares them, and a panic is a test failure"
)]

mod ansi;
mod event;
mod focus;
mod input;
mod key_sequence_parser;
mod key_sequence_parser_test;
mod r#loop;
mod render;
mod state_diff;
mod state_diff_test;
mod style;
mod support;
mod terminal;
mod tui_cascading_stylesheet_test;
mod tui_test;
mod widget;
