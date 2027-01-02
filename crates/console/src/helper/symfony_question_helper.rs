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
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, string};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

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
        QuestionHelper::with_style(PromptStyle::Symfony, None)
    }

    /// `new SymfonyQuestionHelper($dispatcher)`.
    pub fn with_dispatcher(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> QuestionHelper {
        QuestionHelper::with_style(PromptStyle::Symfony, dispatcher)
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
                .map(|value| get_default_choice(choices, &Value::string(string::trim(value))))
                .collect::<Result<Vec<_>>>()?;

            format!(
                " <info>{text_}</info> [<comment>{}</comment>]:",
                OutputFormatter::escape_trailing_backslash(&defaults.join(", "))
            )
        }
        (default, Kind::Choice(choice)) => {
            let shown = get_default_choice(choice.get_choices(), default)?;
            format!(
                " <info>{text_}</info> [<comment>{}</comment>]:",
                OutputFormatter::escape_trailing_backslash(&shown)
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

/// `getDefaultChoice($choices, $default)`: a default that is the text of
/// a choice is shown as it is, any other one as the key of a choice.
fn get_default_choice(choices: &PhpArray, default: &Value) -> Result<String> {
    let shown = text(default)?;
    if choices
        .values()
        .any(|choice| text(choice).is_ok_and(|choice| choice == shown))
    {
        return Ok(shown);
    }

    Key::from_value(default)
        .and_then(|key| choices.get(&key))
        .filter(|choice| !choice.is_null())
        .map_or(Ok(shown), text)
}

/// `getEofShortcut($output)`, as on Linux.
fn get_eof_shortcut() -> &'static str {
    "<comment>Ctrl+D</comment>"
}
