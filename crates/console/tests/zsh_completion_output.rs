//! Port of `ZshCompletionOutputTest`.
//!
//! Upstream: symfony/console Tests/Completion/Output/ZshCompletionOutputTest.php

use php2rs_rustfony_console::completion::output::zsh_completion_output::ZshCompletionOutput;

use crate::completion_output::{R, options_output, values_output};

#[test]
fn testOptionsOutput() -> R {
    assert_eq!(
        "--option1\tFirst Option\n--negatable\tCan be negative\n--no-negatable\tCan be negative\n",
        options_output(&ZshCompletionOutput)?
    );
    Ok(())
}

#[test]
fn testValuesOutput() -> R {
    assert_eq!(
        "Green\tBeans are green\nRed\tRose are red\nYellow\tCanaries are yellow\n",
        values_output(&ZshCompletionOutput)?
    );
    Ok(())
}
