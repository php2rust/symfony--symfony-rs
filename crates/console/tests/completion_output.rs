//! Port of `CompletionOutputTestCase`: the two tests every shell's
//! completion output test runs.
//!
//! Upstream: symfony/console Tests/Completion/Output/CompletionOutputTestCase.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::completion::output::completion_output_interface::CompletionOutputInterface;
use php2rs_rustfony_console::completion::suggestion::{CompletionSuggestions, Suggestion};
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_option::{
    HIDDEN, InputOption, Shortcut, VALUE_NEGATABLE, VALUE_NONE,
};
use php2rs_rustfony_console::output::output::{StreamOutput, VERBOSITY_NORMAL};

pub(crate) type R = Result<(), ConsoleError>;

/// `new StreamOutput(fopen('php://memory', 'rw+'))`, read back.
fn written(
    completion_output: &dyn CompletionOutputInterface,
    suggestions: &CompletionSuggestions,
) -> Result<String, ConsoleError> {
    let mut output = StreamOutput::new(Vec::new(), false, VERBOSITY_NORMAL, None, None);
    completion_output.write(suggestions, &mut output)?;
    Ok(String::from_utf8_lossy(output.get_stream()).into_owned())
}

/// `testOptionsOutput()`.
pub(crate) fn options_output(
    completion_output: &dyn CompletionOutputInterface,
) -> Result<String, ConsoleError> {
    let options = vec![
        InputOption::new(
            "option1",
            Shortcut::One("o"),
            Some(VALUE_NONE),
            "First Option",
            Value::Null,
            SuggestedValues::None,
        )?,
        InputOption::new(
            "hidden",
            Shortcut::One("H"),
            Some(HIDDEN),
            "Hidden Option",
            Value::Null,
            SuggestedValues::None,
        )?,
        InputOption::new(
            "negatable",
            Shortcut::None,
            Some(VALUE_NEGATABLE),
            "Can be negative",
            Value::Null,
            SuggestedValues::None,
        )?,
    ];
    let mut suggestions = CompletionSuggestions::default();
    suggestions.suggest_options(options);
    written(completion_output, &suggestions)
}

/// `testValuesOutput()`.
pub(crate) fn values_output(
    completion_output: &dyn CompletionOutputInterface,
) -> Result<String, ConsoleError> {
    let mut suggestions = CompletionSuggestions::default();
    suggestions.suggest_values(&[
        Value::new_object(Suggestion::new("Green", "Beans are green")),
        Value::new_object(Suggestion::new("Red", "Rose are red")),
        Value::new_object(Suggestion::new("Yellow", "Canaries are yellow")),
    ]);
    written(completion_output, &suggestions)
}
