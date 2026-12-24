//! Port of `BashCompletionOutputTest`.
//!
//! Upstream: symfony/console Tests/Completion/Output/BashCompletionOutputTest.php

use php2rs_rustfony_console::completion::output::bash_completion_output::BashCompletionOutput;

use crate::completion_output::{R, options_output, values_output};

#[test]
fn testOptionsOutput() -> R {
    assert_eq!(
        "--option1\n--negatable\n--no-negatable\n",
        options_output(&BashCompletionOutput)?
    );
    Ok(())
}

#[test]
fn testValuesOutput() -> R {
    assert_eq!(
        "Green\nRed\nYellow\n",
        values_output(&BashCompletionOutput)?
    );
    Ok(())
}
