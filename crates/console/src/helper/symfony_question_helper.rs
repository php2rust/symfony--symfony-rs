//! Port of Symfony\Component\Console\Helper\SymfonyQuestionHelper.php.
//!
//! A [`QuestionHelper`] with the Symfony style's prompt and error block
//! ([`PromptStyle::Symfony`]); `writeError()` is in the question helper,
//! as it only differs when the output is a `SymfonyStyle`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/SymfonyQuestionHelper.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{Key, Value, string};

use super::question_helper::{PromptStyle, QuestionHelper};
use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;
use crate::output::output::{OUTPUT_NORMAL, OutputInterface};
use crate::question::choice_question::to_string;
use crate::question::question::{Kind, Question};

/// `SymfonyQuestionHelper`.
pub struct SymfonyQuestionHelper;

impl SymfonyQuestionHelper {
    /// `new SymfonyQuestionHelper()`.
    #[expect(
        clippy::new_ret_no_self,
        reason = "a SymfonyQuestionHelper is a QuestionHelper with its own prompt"
    )]
    pub fn new() -> QuestionHelper {
        QuestionHelper::with_style(PromptStyle::Symfony)
    }
}

fn text(value: &Value) -> Result<String> {
    Ok(String::from_utf8_lossy(to_string(value)?.as_bytes()).into_owned())
}

/// `writePrompt($output, $question)`.
pub(super) fn write_prompt(
    _helper: &QuestionHelper,
    output: &mut dyn OutputInterface,
    question: &Question,
) -> Result<()> {
    let mut text_ = OutputFormatter::escape_trailing_backslash(question.get_question());
    let default = question.get_default();

    if question.is_multiline() {
        let _ = write!(text_, " (press {} to continue)", get_eof_shortcut());
    }

    let text_ = match (default, question.kind()) {
        (Value::Null, _) => format!(" <info>{text_}</info>:"),
        (default, Kind::Confirmation) => format!(
            " <info>{text_} (yes/no)</info> [<comment>{}</comment>]:",
            if default.is_truthy() { "yes" } else { "no" }
        ),
        (default, Kind::Choice(choice)) if choice.is_multiselect() => {
            let choices = choice.get_choices();
            let default = to_string(default)?;
            let defaults = default
                .as_bytes()
                .split(|&b| b == b',')
                .map(|value| {
                    let value = Value::string(string::trim(value));
                    let choice = Key::from_value(&value)
                        .and_then(|k| choices.get(&k))
                        .filter(|v| !v.is_null());
                    text(choice.unwrap_or(&value))
                })
                .collect::<Result<Vec<_>>>()?;

            format!(
                " <info>{text_}</info> [<comment>{}</comment>]:",
                OutputFormatter::escape_trailing_backslash(&defaults.join(", "))
            )
        }
        (default, Kind::Choice(choice)) => {
            let choices = choice.get_choices();
            let shown = Key::from_value(default)
                .and_then(|k| choices.get(&k))
                .filter(|v| !v.is_null())
                .unwrap_or(default);
            format!(
                " <info>{text_}</info> [<comment>{}</comment>]:",
                OutputFormatter::escape_trailing_backslash(&text(shown)?)
            )
        }
        (default, _) => format!(
            " <info>{text_}</info> [<comment>{}</comment>]:",
            OutputFormatter::escape(&text(default)?)
        ),
    };

    output.writeln(&text_)?;

    let mut prompt = " > ".to_owned();

    if let Some(choice) = question.as_choice() {
        let messages = QuestionHelper::format_choice_question_choices(choice, "comment")?;
        let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
        output.write_messages(&messages, true, OUTPUT_NORMAL)?;

        choice.get_prompt().clone_into(&mut prompt);
    }

    output.write(&prompt)
}

/// `getEofShortcut($output)`, as on Linux.
fn get_eof_shortcut() -> &'static str {
    "<comment>Ctrl+D</comment>"
}
