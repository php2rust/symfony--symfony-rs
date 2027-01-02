//! Port of Symfony\Component\Console\Helper\QuestionHelper.php.
//!
//! `SymfonyQuestionHelper` is the same helper with its own prompt and
//! error writing ([`PromptStyle::Symfony`], in its own module). The
//! static `$stty` flag is process-wide, as PHP's static is.
//!
//! Like the rest of this port, it behaves as on Linux on every system:
//! the Windows paths (`hiddeninput.exe`, code pages, the Ctrl+Z hint) are
//! not taken. Not ported: non-blocking streams (every stream here blocks).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/QuestionHelper.php

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, string};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_string::{AbstractString, UnicodeString};

use super::file_input_helper::FileInputHelper;
use super::formatter_helper::FormatterHelper;
use super::helper::Helper;
use super::helper_set::{HelperInterface, HelperSet};
use super::progress_bar::ProgressBar;
use super::terminal_input_helper::TerminalInputHelper;
use crate::console_events;
use crate::cursor::Cursor;
use crate::event::question_answered_event::QuestionAnsweredEvent;
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::formatter::output_formatter_style::OutputFormatterStyle;
use crate::input::file::input_file::InputFile;
use crate::input::input::Input;
use crate::input::input_stream::InputStream;
use crate::output::output::{OUTPUT_NORMAL, OutputInterface};
use crate::question::choice_question::{Choice, to_string};
use crate::question::question::{AutocompleterCallback, Constraint, Question};
use crate::terminal::{Terminal, shell_exec};

/// `self::$stty`.
static STTY: AtomicBool = AtomicBool::new(true);

/// Which class's `writePrompt()` and `writeError()` the helper uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptStyle {
    /// `QuestionHelper`.
    Default,
    /// `SymfonyQuestionHelper`.
    Symfony,
}

/// `QuestionHelper` (and `SymfonyQuestionHelper`).
pub struct QuestionHelper {
    style: PromptStyle,
    /// `$dispatcher`: answers to questions with constraints are validated
    /// through a `QuestionAnsweredEvent` it dispatches.
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    /// Whether the helper set it belongs to has a `formatter` helper,
    /// recorded when it joins the set (`getHelperSet()->has('formatter')`;
    /// a set does not gain or lose helpers after a question helper joins
    /// it in upstream's uses).
    has_formatter: Mutex<bool>,
}

impl std::fmt::Debug for QuestionHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuestionHelper")
            .field("style", &self.style)
            .field("dispatcher", &self.dispatcher.is_some())
            .finish_non_exhaustive()
    }
}

/// What `Validation::createValidator()->validate($value, $constraints)`
/// gives: the violations' messages, in order.
pub type ConstraintValidator =
    fn(&Value, &[Constraint]) -> std::result::Result<Vec<String>, ConsoleError>;

static CONSTRAINT_VALIDATOR: OnceLock<ConstraintValidator> = OnceLock::new();

/// Installs symfony/validator's `Validation::createValidator()` for the
/// questions with constraints a helper without a dispatcher asks
/// (symfony-validator's `console` feature does). The first one stays.
pub fn register_constraint_validator(validator: ConstraintValidator) {
    let _ = CONSTRAINT_VALIDATOR.set(validator);
}

impl Default for QuestionHelper {
    fn default() -> Self {
        Self::new()
    }
}

/// PHP's `\Error` classes are not `\Exception`s: `catch (\Exception)`
/// does not catch them.
fn is_php_error(error: &ConsoleError) -> bool {
    matches!(error, ConsoleError::Other { class, .. }
        if class == "Error" || (class.ends_with("Error") && !class.ends_with("Exception")))
}

/// `Helper::substr()` on bytes: by graphemes for UTF-8, by bytes
/// otherwise (`mb_detect_encoding()` fails).
fn substr(string: &[u8], from: i64, length: Option<i64>) -> Vec<u8> {
    if let Ok(text) = std::str::from_utf8(string) {
        return Helper::substr(text, from, length).into_bytes();
    }
    let from = usize::try_from(from).unwrap_or(0).min(string.len());
    let end = length.map_or(string.len(), |l| {
        from.saturating_add(usize::try_from(l).unwrap_or(0))
            .min(string.len())
    });
    string[from..end].to_vec()
}

/// `substr($string, $offset)` for a non-negative offset.
fn byte_substr(string: &[u8], offset: usize) -> &[u8] {
    string.get(offset..).unwrap_or_default()
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `mostRecentlyEnteredValue($question, $entered)`.
fn most_recently_entered_value<'a>(question: &Question, entered: &'a [u8]) -> &'a [u8] {
    // only the answers to a multiselect question are separated by commas
    if !question.as_choice().is_some_and(Choice::is_multiselect) {
        return entered;
    }
    let Some(last_comma_pos) = entered.iter().rposition(|&b| b == b',') else {
        return entered;
    };
    let last_choice = string::trim(&entered[last_comma_pos + 1..]);
    if last_choice.is_empty() {
        entered
    } else {
        last_choice
    }
}

/// `$value` of an autocompleter's matches as a string.
fn match_text(value: Option<&Value>) -> Result<Vec<u8>> {
    match value {
        Some(value) => Ok(to_string(value)?.as_bytes().to_vec()),
        None => Ok(Vec::new()),
    }
}

fn count(array: &PhpArray) -> i64 {
    i64::try_from(array.len()).unwrap_or(i64::MAX)
}

impl QuestionHelper {
    /// `new QuestionHelper()`.
    pub fn new() -> Self {
        Self::with_style(PromptStyle::Default, None)
    }

    /// `new QuestionHelper($dispatcher)`.
    pub fn with_dispatcher(dispatcher: Arc<dyn EventDispatcherInterface>) -> Self {
        Self::with_style(PromptStyle::Default, Some(dispatcher))
    }

    pub(crate) fn with_style(
        style: PromptStyle,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        Self {
            style,
            dispatcher,
            has_formatter: Mutex::new(false),
        }
    }

    /// `disableStty()`.
    pub fn disable_stty() {
        STTY.store(false, Ordering::Relaxed);
    }

    /// Turns `stty` back on, as upstream's test does by reflection on
    /// `QuestionHelper::$stty`.
    #[doc(hidden)]
    pub fn enable_stty() {
        STTY.store(true, Ordering::Relaxed);
    }

    /// `ask($input, $output, $question)`.
    pub fn ask(
        &self,
        input: &Input,
        output: &mut dyn OutputInterface,
        question: &Question,
    ) -> Result<Value> {
        // `$output instanceof ConsoleOutputInterface`: its error output.
        let output: &mut dyn OutputInterface = if output.has_error_output() {
            match output.get_error_output() {
                Some(error_output) => error_output,
                None => {
                    return Err(ConsoleError::Logic(
                        "An output with an error output gave none.".to_owned(),
                    ));
                }
            }
        } else {
            output
        };

        if !input.is_interactive() {
            return Self::get_default_answer(question);
        }

        let input_stream = input.get_stream().cloned().unwrap_or(InputStream::Stdin);

        ProgressBar::pause_all()?;

        let result = if question.get_validator().is_none() && question.get_constraints().is_empty()
        {
            self.do_ask(&input_stream, output, question)
        } else {
            self.validate_attempts(&input_stream, output, question)
        };
        let result = match result {
            Err(exception @ ConsoleError::MissingInput(_)) => {
                input.set_interactive(false);
                match Self::get_default_answer(question) {
                    Ok(Value::Null) => Err(exception),
                    fallback_output => fallback_output,
                }
            }
            other => other,
        };
        // finally: an exception there replaces the answer.
        ProgressBar::resume_all()?;
        result
    }

    fn do_ask(
        &self,
        input_stream: &InputStream,
        output: &mut dyn OutputInterface,
        question: &Question,
    ) -> Result<Value> {
        if question.is_file_question() {
            let files = FileInputHelper::new().read_file_input(
                input_stream,
                output,
                question,
                &mut |output| self.write_prompt(output, question),
            )?;
            let mut files = files.into_iter().map(InputFile::into_value);

            return Ok(if question.is_multiple() {
                Value::Array(PhpArray::list(files))
            } else {
                files.next().unwrap_or_default()
            });
        }

        self.write_prompt(output, question)?;

        let autocomplete = question.get_autocompleter_callback();

        let ret = match autocomplete {
            Some(autocomplete)
                if STTY.load(Ordering::Relaxed) && Terminal::has_stty_available() =>
            {
                let autocomplete =
                    Self::autocomplete(output, question, input_stream, autocomplete)?;
                if question.is_trimmable() {
                    string::trim(&autocomplete).to_vec()
                } else {
                    autocomplete
                }
            }
            _ => {
                let mut ret = None;
                if question.is_hidden() {
                    match self.get_hidden_response(output, input_stream, question.is_trimmable()) {
                        Ok(hidden_response) => {
                            ret = Some(if question.is_trimmable() {
                                string::trim(&hidden_response).to_vec()
                            } else {
                                hidden_response
                            });
                        }
                        Err(e) if e.is_runtime() => {
                            if !question.is_hidden_fallback() {
                                return Err(e);
                            }
                        }
                        Err(e) => return Err(e),
                    }
                }

                if let Some(ret) = ret {
                    ret
                } else {
                    let Some(ret) = Self::read_input(input_stream, question)? else {
                        return Err(ConsoleError::MissingInput("Aborted.".to_owned()));
                    };
                    if question.is_trimmable() {
                        string::trim(&ret).to_vec()
                    } else {
                        ret
                    }
                }
            }
        };

        if let Some(section) = output.as_section() {
            section.add_content("", true); // add EOL to the question
            section.add_content(&String::from_utf8_lossy(&ret), true);
        }

        let ret = if ret.is_empty() {
            question.get_default().clone()
        } else {
            Value::string(ret)
        };

        if let Some(normalizer) = question.get_normalizer() {
            return normalizer(ret);
        }

        Ok(ret)
    }

    /// `getDefaultAnswer($question)`.
    fn get_default_answer(question: &Question) -> Result<Value> {
        let default = question.get_default().clone();

        if default.is_null() {
            return Ok(default);
        }

        if let Some(validated) = question.validate(default.clone()) {
            return validated;
        }
        if let Some(choice) = question.as_choice() {
            let choices = choice.get_choices();
            // $choices[$key] ?? $value
            let lookup = |value: Value| {
                Key::from_value(&value)
                    .and_then(|key| choices.get(&key))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(value)
            };

            if !choice.is_multiselect() {
                return Ok(lookup(default));
            }

            let text = to_string(&default)?;
            let values = text
                .as_bytes()
                .split(|&b| b == b',')
                .map(|v| {
                    let v = if question.is_trimmable() {
                        string::trim(v)
                    } else {
                        v
                    };
                    lookup(Value::string(v))
                })
                .collect::<Vec<_>>();
            return Ok(Value::Array(PhpArray::list(values)));
        }

        Ok(default)
    }

    /// `writePrompt($output, $question)`.
    fn write_prompt(&self, output: &mut dyn OutputInterface, question: &Question) -> Result<()> {
        if self.style == PromptStyle::Symfony {
            return super::symfony_question_helper::write_prompt(self, output, question);
        }

        let mut message = question.get_question().to_owned();

        if let Some(choice) = question.as_choice() {
            let mut messages = vec![question.get_question().to_owned()];
            messages.extend(Self::format_choice_question_choices(choice, "info")?);
            let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
            output.write_messages(&messages, true, OUTPUT_NORMAL)?;

            choice.get_prompt().clone_into(&mut message);
        }

        output.write(&message)
    }

    /// `formatChoiceQuestionChoices($question, $tag)`.
    pub(crate) fn format_choice_question_choices(
        choice: &Choice,
        tag: &str,
    ) -> Result<Vec<String>> {
        let choices = choice.get_choices();
        let key_text = |key: &Key| match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };

        let max_width = choices
            .keys()
            .map(|k| Helper::width(&key_text(k)))
            .max()
            .unwrap_or(0);

        let mut messages = Vec::with_capacity(choices.len());
        for (key, value) in choices.iter() {
            let key = key_text(key);
            let padding = " ".repeat(max_width - Helper::width(&key));
            let value = lossy(to_string(value)?.as_bytes());

            let key = OutputFormatter::escape_trailing_backslash(&key);
            messages.push(format!("  [<{tag}>{key}{padding}</{tag}>] {value}"));
        }

        Ok(messages)
    }

    /// `getHelperSet()?->has('formatter')`.
    fn has_formatter(&self) -> bool {
        *self
            .has_formatter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `writeError($output, $error)`.
    fn write_error(&self, output: &mut dyn OutputInterface, error: &ConsoleError) -> Result<()> {
        if self.style == PromptStyle::Symfony
            && let Some(style) = output.as_symfony_style()
        {
            style.new_line(1)?;
            return style.error(&[error.message()]);
        }

        let message = if self.has_formatter() {
            FormatterHelper::new().format_block(&[error.message()], "error", false)
        } else {
            format!(
                "<error>{}</error>",
                OutputFormatter::escape_trailing_backslash(error.message())
            )
        };

        output.writeln(&message)
    }

    /// `autocomplete($output, $question, $inputStream, $autocomplete)`.
    fn autocomplete(
        output: &mut dyn OutputInterface,
        question: &Question,
        input_stream: &InputStream,
        autocomplete: &AutocompleterCallback,
    ) -> Result<Vec<u8>> {
        let matches = autocomplete(b"")?;
        let mut input_helper = TerminalInputHelper::new(input_stream, true)?;

        // Disable icanon (so we can fread each keypress) and echo (we'll do echoing here instead)
        shell_exec("stty -icanon -echo");

        // Add highlighted text style
        output.get_formatter().set_style(
            "hl",
            OutputFormatterStyle::new(Some("black"), Some("white"), &[])?,
        );

        let full_choice = Self::read_keypresses(
            output,
            question,
            input_stream,
            autocomplete,
            matches,
            &input_helper,
        );
        // Restore the terminal so it behaves normally again
        input_helper.finish();

        full_choice
    }

    /// The `try` block of `autocomplete()`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream loop, kept whole to follow it line by line"
    )]
    fn read_keypresses(
        output: &mut dyn OutputInterface,
        question: &Question,
        input_stream: &InputStream,
        autocomplete: &AutocompleterCallback,
        mut matches: PhpArray,
        input_helper: &TerminalInputHelper,
    ) -> Result<Vec<u8>> {
        // a cursor on the output, as upstream's $cursor
        fn cursor<'a>(output: &'a mut dyn OutputInterface, stream: &InputStream) -> Cursor<'a> {
            Cursor::new(output, Some(stream.clone()))
        }

        let mut full_choice: Vec<u8> = Vec::new();
        let mut ret: Vec<u8> = Vec::new();

        let mut i: i64 = 0;
        let mut ofs: i64 = -1;
        let mut num_matches = count(&matches);

        // Read a keypress
        while !input_stream.feof()? {
            input_helper.wait_for_input();
            let c = input_stream.fread(1)?;

            // as opposed to fgets(), fread() returns an empty string when the stream content is empty, not false.
            let Some(mut c) =
                c.filter(|c| !(ret.is_empty() && c.is_empty() && question.get_default().is_null()))
            else {
                return Err(ConsoleError::MissingInput(format!(
                    "Aborted while asking: {}",
                    question.get_question()
                )));
            };

            if c == b"\x7f" {
                // Backspace Character
                if num_matches == 0 && i != 0 {
                    i -= 1;
                    let last = UnicodeString::new(&lossy(&full_choice)).slice(-1, None);
                    let width = i64::try_from(last.width(false)).unwrap_or(i64::MAX);
                    cursor(output, input_stream).move_left(width)?;

                    full_choice = substr(&full_choice, 0, Some(i));
                }

                if i == 0 {
                    ofs = -1;
                    matches = autocomplete(&ret)?;
                    num_matches = count(&matches);
                } else {
                    num_matches = 0;
                }

                // Pop the last character off the end of our string
                ret = substr(&ret, 0, Some(i));
            } else if c == b"\x1b" {
                // Did we read an escape sequence?
                c.extend(input_stream.fread(2)?.unwrap_or_default());

                // A CSI sequence ends with a byte in the 0x40-0x7E range, preceded by any number of
                // parameter and intermediate bytes; consume them all so that none leaks into the answer
                if c.get(1) == Some(&b'[') {
                    while c.last().is_some_and(|o| (0x20..=0x3f).contains(o)) {
                        let next = input_stream.fread(1)?.unwrap_or_default();
                        if next.is_empty() {
                            break;
                        }
                        c.extend(next);
                    }
                }

                // A = Up Arrow. B = Down Arrow
                if let Some(&arrow @ (b'A' | b'B')) = c.get(2) {
                    if arrow == b'A' && ofs == -1 {
                        ofs = 0;
                    }

                    if num_matches == 0 {
                        continue;
                    }

                    ofs += if arrow == b'A' { -1 } else { 1 };
                    ofs = (num_matches + ofs) % num_matches;
                }
            } else if c.is_empty() || c[0] < 32 {
                if c == b"\t" || c == b"\n" {
                    if num_matches > 0 && ofs != -1 {
                        ret = match_text(matches.get(&Key::Int(ofs)))?;
                        // Echo out remaining chars for current match
                        let remaining_characters = byte_substr(
                            &ret,
                            most_recently_entered_value(question, &full_choice).len(),
                        )
                        .to_vec();
                        output.write(&lossy(&remaining_characters))?;
                        full_choice.extend(&remaining_characters);
                        i = match std::str::from_utf8(&full_choice) {
                            Ok(text) => i64::try_from(text.chars().count()).unwrap_or(i64::MAX),
                            Err(_) => i64::try_from(full_choice.len()).unwrap_or(i64::MAX),
                        };

                        let mut filtered = PhpArray::new();
                        for (key, value) in autocomplete(&ret)?.iter() {
                            if ret.is_empty() || match_text(Some(value))?.starts_with(&ret) {
                                filtered.insert(key.clone(), value.clone());
                            }
                        }
                        matches = filtered;
                        // $numMatches = \count($matches): set to 0 below
                        // or left by the break
                        ofs = -1;
                    }

                    if c == b"\n" {
                        output.write("\n")?;
                        break;
                    }

                    num_matches = 0;
                }

                continue;
            } else {
                if c[0] >= 0x80 {
                    let more = match c[0] & 0xf0 {
                        0xc0 | 0xd0 => 1,
                        0xe0 => 2,
                        0xf0 => 3,
                        // fread($stream, null): the length must be positive
                        _ => {
                            return Err(ConsoleError::Other {
                                class: "ValueError".to_owned(),
                                message: "fread(): Argument #2 ($length) must be greater than 0"
                                    .to_owned(),
                            });
                        }
                    };
                    c.extend(input_stream.fread(more)?.unwrap_or_default());
                }

                output.write(&lossy(&c))?;
                ret.extend(&c);
                full_choice.extend(&c);
                i += 1;

                let temp_ret = if question.as_choice().is_some_and(Choice::is_multiselect) {
                    most_recently_entered_value(question, &full_choice).to_vec()
                } else {
                    ret.clone()
                };

                num_matches = 0;
                ofs = 0;

                for value in autocomplete(&ret)?.values() {
                    // If typed characters match the beginning chunk of value (e.g. [AcmeDe]moBundle)
                    if match_text(Some(value))?.starts_with(&temp_ret) {
                        matches.insert(Key::Int(num_matches), value.clone());
                        num_matches += 1;
                    }
                }
            }

            cursor(output, input_stream).clear_line_after()?;

            if num_matches > 0 && ofs != -1 {
                cursor(output, input_stream).save_position()?;
                // Write highlighted text, complete the partially entered response
                let characters_entered = most_recently_entered_value(question, &full_choice).len();
                let completion = match_text(matches.get(&Key::Int(ofs)))?;
                output.write(&format!(
                    "<hl>{}</hl>",
                    OutputFormatter::escape_trailing_backslash(&lossy(byte_substr(
                        &completion,
                        characters_entered
                    )))
                ))?;
                cursor(output, input_stream).restore_position()?;
            }
        }

        Ok(full_choice)
    }

    /// `getHiddenResponse($output, $inputStream, $trimmable)`.
    fn get_hidden_response(
        &self,
        output: &mut dyn OutputInterface,
        input_stream: &InputStream,
        trimmable: bool,
    ) -> Result<Vec<u8>> {
        let mut input_helper = None;

        if STTY.load(Ordering::Relaxed) && Terminal::has_stty_available() {
            input_helper = Some(TerminalInputHelper::new(input_stream, true)?);
            shell_exec("stty -echo");
        } else if Self::is_interactive_input(input_stream)? {
            return Err(ConsoleError::Runtime(
                "Unable to hide the response.".to_owned(),
            ));
        }

        let value = Self::do_read_input(input_stream, None);
        // Restore the terminal so it behaves normally again
        if let Some(input_helper) = &mut input_helper {
            input_helper.finish();
        }
        let mut value = value?;

        if value.len() == 4095 {
            let message = "The value was possibly truncated by your shell or terminal emulator";
            if let Some(style) = output.as_symfony_style() {
                style.warning(&[message])?;
            } else if self.has_formatter() {
                let block = FormatterHelper::new().format_block(&[message], "comment", false);
                output.writeln(&block)?;
            } else {
                output.writeln(&format!("<comment>{message}</comment>"))?;
            }
        }

        if trimmable {
            value = string::trim(&value).to_vec();
        }
        output.writeln("")?;

        Ok(value)
    }

    /// `validateAttempts($interviewer, $output, $question)`.
    /// `validateConstraints($value, $constraints)`.
    fn validate_constraints(&self, value: &Value, constraints: &[Constraint]) -> Result<()> {
        if let Some(dispatcher) = &self.dispatcher {
            let mut event = QuestionAnsweredEvent::new(value.clone(), constraints.to_vec());
            dispatcher
                .dispatch(&mut event, Some(console_events::QUESTION_ANSWERED))
                .map_err(ConsoleError::from_throwable)?;

            if let Some(violation) = event.get_violations().first() {
                return Err(ConsoleError::InvalidArgument(violation.clone()));
            }

            return Ok(());
        }

        let Some(validator) = CONSTRAINT_VALIDATOR.get() else {
            return Err(ConsoleError::Thrown(
                php2rs_compatibility_tools::value::value::Thrown::new(
                    "Error",
                    "Class \"Symfony\\Component\\Validator\\Validation\" not found",
                    0,
                ),
            ));
        };
        if let Some(violation) = validator(value, constraints)?.into_iter().next() {
            return Err(ConsoleError::InvalidArgument(violation));
        }
        Ok(())
    }

    fn validate_attempts(
        &self,
        input_stream: &InputStream,
        output: &mut dyn OutputInterface,
        question: &Question,
    ) -> Result<Value> {
        let mut error: Option<ConsoleError> = None;
        let mut attempts = question.get_max_attempts();

        // while (null === $attempts || $attempts--)
        while attempts.is_none_or(|a| a != 0) {
            if let Some(a) = &mut attempts {
                *a -= 1;
            }
            if let Some(error) = &error {
                self.write_error(output, error)?;
            }

            let result = self
                .do_ask(input_stream, output, question)
                .and_then(|mut value| {
                    // The validator of a choice question turns the typed text into the selected choices
                    let is_choice = question.as_choice().is_some();
                    if is_choice && let Some(validated) = question.validate(value.clone()) {
                        value = validated?;
                    }

                    let constraints = question.get_constraints();
                    if !constraints.is_empty() {
                        match &value {
                            // Validate each collected file individually rather than the whole list.
                            Value::Array(files) if question.is_multiple() => {
                                for file in files.values() {
                                    self.validate_constraints(file, constraints)?;
                                }
                            }
                            value => self.validate_constraints(value, constraints)?,
                        }
                    }
                    if is_choice {
                        return Ok(value);
                    }
                    question.validate(value.clone()).unwrap_or(Ok(value))
                });
            match result {
                Ok(value) => return Ok(value),
                Err(e @ ConsoleError::MissingInput(_)) => return Err(error.unwrap_or(e)),
                Err(e) if e.is_runtime() || is_php_error(&e) => return Err(e),
                Err(e) => error = Some(e),
            }
        }

        Err(error.unwrap_or_else(|| ConsoleError::Other {
            class: "TypeError".to_owned(),
            message: "Can only throw objects".to_owned(),
        }))
    }

    /// `isInteractiveInput($inputStream)`.
    fn is_interactive_input(input_stream: &InputStream) -> Result<bool> {
        static STDIN_IS_INTERACTIVE: OnceLock<bool> = OnceLock::new();
        if input_stream.uri()?.as_ref().map(PhpString::as_bytes) != Some(b"php://stdin") {
            return Ok(false);
        }

        Ok(*STDIN_IS_INTERACTIVE.get_or_init(|| std::io::stdin().is_terminal()))
    }

    /// `readInput($inputStream, $question)`: `None` for PHP's `false`.
    fn read_input(input_stream: &InputStream, question: &Question) -> Result<Option<Vec<u8>>> {
        if let Some(timeout_seconds) = question.get_timeout()
            && Self::is_interactive_input(input_stream)?
        {
            let seconds = u64::try_from(timeout_seconds).map_err(|_| ConsoleError::Other {
                class: "ValueError".to_owned(),
                message:
                    "stream_select(): Argument #4 ($seconds) must be greater than or equal to 0"
                        .to_owned(),
            })?;
            if !input_stream.wait_readable(Duration::from_secs(seconds)) {
                return Err(ConsoleError::MissingInput(format!(
                    "Timed out after waiting for input for {timeout_seconds} second{}.",
                    if timeout_seconds == 1 { "" } else { "s" }
                )));
            }
        }

        if !question.is_multiline() {
            return Self::do_read_input(input_stream, None).map(Some);
        }

        let Some(multi_line_stream_reader) = Self::clone_input_stream(input_stream)? else {
            return Ok(None);
        };

        let ret = Self::do_read_input(&multi_line_stream_reader, Some(b'\x04'))?;

        if input_stream.seekable()?.unwrap_or(false)
            && let Some(offset) = multi_line_stream_reader.ftell()?
        {
            input_stream.fseek(offset)?;
        }

        Ok(Some(ret))
    }

    /// `cloneInputStream($inputStream)`.
    fn clone_input_stream(input_stream: &InputStream) -> Result<Option<InputStream>> {
        let seekable = input_stream.seekable()?.unwrap_or(false);
        let mode = input_stream
            .mode()?
            .map_or_else(|| b"rb".to_vec(), |m| m.as_bytes().to_vec());
        let Some(uri) = input_stream.uri()? else {
            return Ok(None);
        };

        let Some(clone_stream) = input_stream.reopen(uri.as_bytes(), &mode)? else {
            return Err(ConsoleError::Other {
                class: "TypeError".to_owned(),
                message: "fseek(): Argument #1 ($stream) must be of type resource, bool given"
                    .to_owned(),
            });
        };

        // For seekable and writable streams, add all the same data to the
        // cloned stream and then seek to the same offset.
        if seekable && !matches!(mode.as_slice(), b"r" | b"rb" | b"rt") {
            let offset = input_stream.ftell()?.unwrap_or(0);
            input_stream.rewind()?;
            input_stream.copy_to(&clone_stream)?;
            input_stream.fseek(offset)?;
            clone_stream.fseek(offset)?;
        }

        Ok(Some(clone_stream))
    }

    /// `doReadInput($inputStream, $exitChar)`.
    fn do_read_input(input_stream: &InputStream, exit_char: Option<u8>) -> Result<Vec<u8>> {
        let mut ret = Vec::new();
        let helper = TerminalInputHelper::new(input_stream, false)?;

        if input_stream.feof()? {
            return Err(ConsoleError::MissingInput("Aborted.".to_owned()));
        }

        while !input_stream.feof()? {
            helper.wait_for_input();
            let char = input_stream.fread(1)?;

            // as opposed to fgets(), fread() returns an empty string when the stream content is empty, not false.
            let Some(char) = char.filter(|c| !(ret.is_empty() && c.is_empty())) else {
                return Err(ConsoleError::MissingInput("Aborted.".to_owned()));
            };

            if (ret.is_empty() && char == b"\n")
                || exit_char.is_some_and(|e| char.as_slice() == [e])
            {
                break;
            }

            ret.extend(&char);

            if exit_char.is_none() && char == b"\n" {
                break;
            }
        }

        Ok(ret)
    }
}

impl HelperInterface for QuestionHelper {
    fn get_name(&self) -> &'static str {
        "question"
    }

    fn set_helper_set(&self, helper_set: &HelperSet) {
        *self
            .has_formatter
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = helper_set.has("formatter");
    }
}
