//! Port of `FishCompletionOutputTest`.
//!
//! Upstream: symfony/console Tests/Completion/Output/FishCompletionOutputTest.php

use php2rs_rustfony_console::completion::output::fish_completion_output::FishCompletionOutput;

use crate::completion_output::{R, options_output, values_output};

#[test]
fn testOptionsOutput() -> R {
    assert_eq!(
        "--option1\tFirst Option\n--negatable\tCan be negative\n--no-negatable\tCan be negative",
        options_output(&FishCompletionOutput)?
    );
    Ok(())
}

#[test]
fn testValuesOutput() -> R {
    assert_eq!(
        "Green\tBeans are green\nRed\tRose are red\nYellow\tCanaries are yellow",
        values_output(&FishCompletionOutput)?
    );
    Ok(())
}
