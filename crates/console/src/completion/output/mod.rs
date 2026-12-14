//! `Symfony\Component\Console\Completion\Output`.
//!
//! Upstream: none

pub mod bash_completion_output;
pub mod completion_output_interface;
pub mod fish_completion_output;
pub mod zsh_completion_output;

/// `$value . ($description ? "\t".$description : '')`.
fn with_description(value: &str, description: &str) -> String {
    // PHP truthiness: "" and "0" are false
    if description.is_empty() || description == "0" {
        return value.to_owned();
    }
    format!("{value}\t{description}")
}

/// The lines Fish and Zsh print: each value and option, with its
/// description.
fn described_lines(
    suggestions: &crate::completion::suggestion::CompletionSuggestions,
) -> Vec<String> {
    let mut values = Vec::new();
    for value in suggestions.get_value_suggestions() {
        values.push(with_description(value.get_value(), value.get_description()));
    }
    for option in suggestions.get_option_suggestions() {
        values.push(with_description(
            &format!("--{}", option.get_name()),
            option.get_description(),
        ));
        if option.is_negatable() {
            values.push(with_description(
                &format!("--no-{}", option.get_name()),
                option.get_description(),
            ));
        }
    }
    values
}
