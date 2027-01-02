//! Port of Symfony\Component\Console\Style\SymfonyStyle.php, with
//! OutputStyle.php (the output it decorates) and StyleInterface.php.
//!
//! A `SymfonyStyle` borrows its command's input and output. Like upstream
//! it keeps the last two bytes it wrote in a `TrimmedBufferOutput`, to know
//! how many blank lines to put before a block or text. Tables are written
//! to the decorated output directly, as upstream's are.
//!
//! `createTable()` and `createTree()` write to a new section when the
//! output is a `ConsoleOutput`; the style keeps the table's section.
//!
//! A [`ProgressBar`] keeps its output for its whole life, but the style
//! only borrows its output. So the style's bars write to a buffer that
//! the style copies to its output (the error output of a `ConsoleOutput`,
//! as upstream's bar) after each progress call and before each write; on
//! a section the bar writes to the section itself.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Style/SymfonyStyle.php Style/OutputStyle.php Style/StyleInterface.php

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::helper::helper::Helper;
use crate::helper::output_wrapper::OutputWrapper;
use crate::helper::progress_bar::{Iterate, ProgressBar};
use crate::helper::symfony_question_helper::SymfonyQuestionHelper;
use crate::helper::table::{Row, Table};
use crate::helper::table_cell::{Cell, CellOption, TableCell};
use crate::helper::tree_helper::{TreeHelper, TreeOutput};
use crate::helper::tree_node::TreeNode;
use crate::helper::tree_style::TreeStyle;
use crate::input::input::Input;
use crate::output::console_section_output::ConsoleSectionOutput;
use crate::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, Output, OutputInterface, Sink};
use crate::output::shared_output::{SharedOutput, SharedOutputRef};
use crate::output::trimmed_buffer_output::TrimmedBufferOutput;
use crate::php::sprintf_s;
use crate::question::choice_question::to_string;
use crate::question::question::{Callback, Question};
use crate::terminal::Terminal;

pub const MAX_LINE_LENGTH: i64 = 120;

/// One entry of `definitionList()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DefinitionItem {
    /// A title spanning both columns (`'A title'`).
    Title(String),
    /// `['key' => 'value']`.
    Pair(Cell, Cell),
    /// `new TableSeparator()`.
    Separator,
}

/// `StyleInterface`: the part of it a question helper writes with.
pub trait StyleInterface: OutputInterface {
    /// `newLine($count)`.
    fn new_line(&mut self, count: usize) -> Result<()>;
    /// `error($message)`.
    fn error(&mut self, messages: &[&str]) -> Result<()>;
    /// `warning($message)`.
    fn warning(&mut self, messages: &[&str]) -> Result<()>;
}

/// `SymfonyStyle`.
pub struct SymfonyStyle<'a> {
    input: &'a Input,
    output: &'a mut dyn OutputInterface,
    line_length: i64,
    buffered_output: TrimmedBufferOutput,
    /// The section `createTable()` made last.
    table_section: Option<ConsoleSectionOutput>,
    /// `$progressBar`.
    progress_bar: Option<ProgressBar>,
    /// What the style's progress bars wrote and the output does not have yet.
    progress_buffer: Option<Arc<Mutex<Output<Pending>>>>,
    /// `$dispatcher`.
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

/// The bytes a style's progress bar wrote.
#[derive(Debug, Default)]
struct Pending(Vec<u8>);

impl Sink for Pending {
    fn do_write(&mut self, message: &str, newline: bool) {
        self.0.extend_from_slice(message.as_bytes());
        if newline {
            self.0.push(b'\n');
        }
    }
}

/// The generator `progressIterate()` returns.
pub struct ProgressIterate<'s, 'a, I> {
    style: &'s mut SymfonyStyle<'a>,
    inner: Iterate<ProgressBar, I>,
    done: bool,
}

impl<I: Iterator> Iterator for ProgressIterate<'_, '_, I> {
    type Item = Result<I::Item>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let item = self.inner.next();
        if let Err(error) = self.style.flush_progress() {
            self.done = true;
            return Some(Err(error));
        }
        if item.is_none() {
            self.done = true;
            return self.style.new_line(2).err().map(Err);
        }
        item
    }
}

/// A style and its error style ([`SymfonyStyle::with_error_style`]):
/// without an error output, `getErrorStyle()` is the style itself.
pub struct StyleWithErrorStyle<'a> {
    io: SymfonyStyle<'a>,
    error_io: Option<SymfonyStyle<'a>>,
}

impl<'a> StyleWithErrorStyle<'a> {
    /// `$io`.
    pub const fn io(&mut self) -> &mut SymfonyStyle<'a> {
        &mut self.io
    }

    /// `$errorIo`.
    pub fn error_io(&mut self) -> &mut SymfonyStyle<'a> {
        self.error_io.as_mut().unwrap_or(&mut self.io)
    }
}

/// `$style` truthiness: "" and "0" are false.
fn truthy(s: Option<&str>) -> bool {
    s.is_some_and(|s| !s.is_empty() && s != "0")
}

impl<'a> SymfonyStyle<'a> {
    /// `new SymfonyStyle($input, $output)`.
    pub fn new(input: &'a Input, output: &'a mut dyn OutputInterface) -> Result<Self> {
        // DIRECTORY_SEPARATOR is '/', as on Linux: two bytes are kept
        let formatter = output.get_formatter().clone();
        let buffered_output =
            TrimmedBufferOutput::new(2, Some(output.get_verbosity()), false, Some(formatter))?;
        let width = match Terminal.get_width() {
            0 => MAX_LINE_LENGTH,
            width => width,
        };
        Ok(Self {
            input,
            output,
            line_length: width.min(MAX_LINE_LENGTH),
            buffered_output,
            table_section: None,
            progress_bar: None,
            progress_buffer: None,
            dispatcher: None,
        })
    }

    /// `new SymfonyStyle($input, $output, $dispatcher)`: the answers to
    /// questions with constraints are validated through the dispatcher.
    #[must_use]
    pub fn with_dispatcher(
        mut self,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        self.dispatcher = dispatcher;
        self
    }

    /// The input the style was made with.
    pub fn input(&self) -> &Input {
        self.input
    }

    /// The output the style was made with (a command's `$output`): what
    /// is written to it directly is not in the style's buffer, as when a
    /// PHP command writes to `$output` beside its `SymfonyStyle`.
    pub fn output(&mut self) -> &mut dyn OutputInterface {
        &mut *self.output
    }

    /// `block($messages, $type, $style, $prefix, $padding, $escape)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    pub fn block(
        &mut self,
        messages: &[&str],
        kind: Option<&str>,
        style: Option<&str>,
        prefix: &str,
        padding: bool,
        escape: bool,
    ) -> Result<()> {
        self.auto_prepend_block()?;
        let lines = self.create_block(messages, kind, style, prefix, padding, escape)?;
        self.writeln_all(&lines, OUTPUT_NORMAL)?;
        self.new_line(1)
    }

    /// `title($message)`.
    pub fn title(&mut self, message: &str) -> Result<()> {
        self.heading(message, "=")
    }

    /// `section($message)`.
    pub fn section(&mut self, message: &str) -> Result<()> {
        self.heading(message, "-")
    }

    fn heading(&mut self, message: &str, underline: &str) -> Result<()> {
        self.auto_prepend_block()?;
        let width = self.get_longest_line_width(message)?;
        self.writeln_all(
            &[
                format!(
                    "<comment>{}</>",
                    OutputFormatter::escape_trailing_backslash(message)
                ),
                format!("<comment>{}</>", underline.repeat(width)),
            ],
            OUTPUT_NORMAL,
        )?;
        self.new_line(1)
    }

    /// `getLongestLineWidth($message)`.
    fn get_longest_line_width(&mut self, message: &str) -> Result<usize> {
        let text = Helper::remove_decoration(self.output.get_formatter(), message)?;
        Ok(text
            .replace("\r\n", "\n")
            .split(['\r', '\n'])
            .map(Helper::width)
            .max()
            .unwrap_or(0))
    }

    /// `listing($elements)`.
    pub fn listing(&mut self, elements: &[&str]) -> Result<()> {
        self.auto_prepend_text()?;
        let elements: Vec<String> = elements
            .iter()
            .map(|element| format!(" * {}", indent_next_lines(element)))
            .collect();
        self.writeln_all(&elements, OUTPUT_NORMAL)?;
        self.new_line(1)
    }

    /// `text($message)`.
    pub fn text(&mut self, messages: &[&str]) -> Result<()> {
        self.auto_prepend_text()?;
        for message in messages {
            self.writeln_all(&[format!(" {message}")], OUTPUT_NORMAL)?;
        }
        Ok(())
    }

    /// `comment($message)`.
    pub fn comment(&mut self, messages: &[&str]) -> Result<()> {
        self.block(
            messages,
            None,
            None,
            "<fg=default;bg=default> // </>",
            false,
            false,
        )
    }

    /// `success($message)`.
    pub fn success(&mut self, messages: &[&str]) -> Result<()> {
        self.block(
            messages,
            Some("OK"),
            Some("fg=black;bg=green"),
            " ",
            true,
            true,
        )
    }

    /// `error($message)`.
    pub fn error(&mut self, messages: &[&str]) -> Result<()> {
        self.block(
            messages,
            Some("ERROR"),
            Some("fg=white;bg=red"),
            " ",
            true,
            true,
        )
    }

    /// `warning($message)`.
    pub fn warning(&mut self, messages: &[&str]) -> Result<()> {
        self.block(
            messages,
            Some("WARNING"),
            Some("fg=black;bg=yellow"),
            " ",
            true,
            true,
        )
    }

    /// `note($message)`.
    pub fn note(&mut self, messages: &[&str]) -> Result<()> {
        self.block(
            messages,
            Some("NOTE"),
            Some("fg=yellow"),
            " ! ",
            false,
            true,
        )
    }

    /// `info($message)`.
    pub fn info(&mut self, messages: &[&str]) -> Result<()> {
        self.block(messages, Some("INFO"), Some("fg=green"), " ", true, true)
    }

    /// `caution($message)`.
    pub fn caution(&mut self, messages: &[&str]) -> Result<()> {
        self.block(
            messages,
            Some("CAUTION"),
            Some("fg=white;bg=red"),
            " ! ",
            true,
            true,
        )
    }

    /// `outlineBlock($messages, $type, $style, $padding, $escape)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    pub fn outline_block(
        &mut self,
        messages: &[&str],
        kind: Option<&str>,
        style: Option<&str>,
        padding: bool,
        escape: bool,
    ) -> Result<()> {
        self.auto_prepend_block()?;
        let lines = self.create_outline_block(messages, kind, style, padding, escape)?;
        self.writeln_all(&lines, OUTPUT_NORMAL)?;
        self.new_line(1)
    }

    pub fn outline_success(&mut self, messages: &[&str]) -> Result<()> {
        self.outline_block(messages, Some("✅ Success"), Some("fg=green"), true, true)
    }

    pub fn outline_error(&mut self, messages: &[&str]) -> Result<()> {
        self.outline_block(messages, Some("❌ Error"), Some("fg=red"), true, true)
    }

    pub fn outline_warning(&mut self, messages: &[&str]) -> Result<()> {
        self.outline_block(messages, Some("⚠️ Warning"), Some("fg=yellow"), true, true)
    }

    pub fn outline_note(&mut self, messages: &[&str]) -> Result<()> {
        self.outline_block(messages, Some("📝 Note"), Some("fg=blue"), true, true)
    }

    pub fn outline_info(&mut self, messages: &[&str]) -> Result<()> {
        self.outline_block(messages, Some("ℹ️ Info"), Some("fg=green"), true, true)
    }

    pub fn outline_caution(&mut self, messages: &[&str]) -> Result<()> {
        self.outline_block(messages, Some("🚨 Caution"), Some("fg=red"), true, true)
    }

    /// `table($headers, $rows)` with one row of headers.
    pub fn table(&mut self, headers: Vec<Cell>, rows: Vec<Row>) -> Result<()> {
        self.create_table()?
            .set_headers(headers)
            .set_rows(rows)
            .render()?;
        self.new_line(1)
    }

    /// `table($headers, $rows)` with rows of headers.
    pub fn table_with_header_rows(&mut self, headers: Vec<Row>, rows: Vec<Row>) -> Result<()> {
        self.create_table()?
            .set_header_rows(headers)
            .set_rows(rows)
            .render()?;
        self.new_line(1)
    }

    /// `horizontalTable($headers, $rows)`.
    pub fn horizontal_table(&mut self, headers: Vec<Cell>, rows: Vec<Row>) -> Result<()> {
        self.create_table()?
            .set_horizontal(true)
            .set_headers(headers)
            .set_rows(rows)
            .render()?;
        self.new_line(1)
    }

    /// `definitionList(...$list)`.
    pub fn definition_list(&mut self, list: &[DefinitionItem]) -> Result<()> {
        let mut headers = Vec::with_capacity(list.len());
        let mut row = Vec::with_capacity(list.len());
        for value in list {
            match value {
                DefinitionItem::Separator => {
                    let separator = Cell::Table(TableCell::separator(&[])?);
                    headers.push(separator.clone());
                    row.push(separator);
                }
                DefinitionItem::Title(title) => {
                    headers.push(Cell::Table(TableCell::with_options(
                        title.as_str(),
                        &[("colspan", CellOption::Int(2))],
                    )?));
                    row.push(Cell::null());
                }
                DefinitionItem::Pair(key, value) => {
                    headers.push(key.clone());
                    row.push(value.clone());
                }
            }
        }
        self.horizontal_table(headers, vec![Row::cells(row)])
    }

    /// `writeln($messages, $type)`: each message to the output and to the
    /// buffer.
    pub fn writeln_all<S: AsRef<str>>(&mut self, messages: &[S], kind: i64) -> Result<()> {
        self.flush_progress()?;
        for message in messages {
            self.output
                .write_messages(&[message.as_ref()], true, kind)?;
            self.write_buffer(message.as_ref(), true, kind)?;
        }
        Ok(())
    }

    /// `write($messages, $newline, $type)`.
    pub fn write_all<S: AsRef<str>>(
        &mut self,
        messages: &[S],
        newline: bool,
        kind: i64,
    ) -> Result<()> {
        self.flush_progress()?;
        for message in messages {
            self.output
                .write_messages(&[message.as_ref()], newline, kind)?;
            self.write_buffer(message.as_ref(), newline, kind)?;
        }
        Ok(())
    }

    /// `ask($question, $default, $validator)`.
    pub fn ask(
        &mut self,
        question: &str,
        default: Option<&str>,
        validator: Option<Callback>,
    ) -> Result<Value> {
        let mut question = Question::new(question, default.map_or(Value::Null, Value::from));
        question.set_validator(validator);

        self.ask_question(&question)
    }

    /// `askHidden($question, $validator)`.
    pub fn ask_hidden(&mut self, question: &str, validator: Option<Callback>) -> Result<Value> {
        let mut question = Question::new(question, Value::Null);

        question.set_hidden(true)?;
        question.set_validator(validator);

        self.ask_question(&question)
    }

    /// `confirm($question, $default)`.
    pub fn confirm(&mut self, question: &str, default: bool) -> Result<bool> {
        Ok(self
            .ask_question(&Question::confirmation(question, default, None))?
            .is_truthy())
    }

    /// `askFile($question)`: an `InputFile` value, or null (a
    /// non-interactive input's default).
    pub fn ask_file(&mut self, question: &str) -> Result<Value> {
        self.ask_question(&Question::file(question, true, true)?)
    }

    /// `askFiles($question)`: a list of `InputFile` values, which the user
    /// gives e.g. by dragging and dropping several files at once or by
    /// pasting space-separated paths.
    pub fn ask_files(&mut self, question: &str) -> Result<Value> {
        self.ask_question(&Question::file(question, true, true)?.with_multiple(true))
    }

    /// `choice($question, $choices, $default, $multiSelect)`.
    pub fn choice(
        &mut self,
        question: &str,
        choices: PhpArray,
        default: Value,
        multi_select: bool,
    ) -> Result<Value> {
        let mut default = default;
        if !default.is_null() {
            // array_flip($choices)
            let mut values = PhpArray::new();
            for (key, value) in choices.iter() {
                if let Some(value) = Key::from_value(value)
                    .filter(|_| matches!(value, Value::Int(_) | Value::String(_)))
                {
                    values.insert(
                        value,
                        match key {
                            Key::Int(i) => Value::Int(*i),
                            Key::Str(s) => Value::String(s.clone()),
                        },
                    );
                }
            }
            if matches!(default, Value::Float(_)) {
                default = Value::String(to_string(&default)?);
            }
            // isset($values[$default]) ? $values[$default] : $default
            let flipped = |value: &Value| {
                Key::from_value(value)
                    .and_then(|key| values.get(&key))
                    .cloned()
            };
            let key = flipped(&default).unwrap_or(default);
            default = match flipped(&key) {
                Some(_) => Key::from_value(&key)
                    .and_then(|key| choices.get(&key))
                    .cloned()
                    .unwrap_or_default(),
                None => key,
            };
        }

        let mut question_choice = Question::choice(question, choices, default)?;
        question_choice.set_multiselect(multi_select);

        self.ask_question(&question_choice)
    }

    /// `askQuestion($question)`.
    pub fn ask_question(&mut self, question: &Question) -> Result<Value> {
        if self.input.is_interactive() {
            self.auto_prepend_block()?;
        }

        // $this->questionHelper ??= new SymfonyQuestionHelper(): it keeps
        // no state between questions
        let question_helper = SymfonyQuestionHelper::with_dispatcher(self.dispatcher.clone());

        let input = self.input;
        let answer = question_helper.ask(input, self, question)?;

        if self.input.is_interactive() {
            if let Some(section) = self.output.as_section() {
                // add the new line of the `return` to submit the input to ConsoleSectionOutput, because ConsoleSectionOutput is holding all it's lines.
                // this is relevant when a `ConsoleSectionOutput::clear` is called.
                // the section already renders the prompt as a whole line, so an extra
                // newLine() here would leave a doubled blank line below the answer; only
                // keep the buffer in sync so autoPrependBlock() spaces the next block.
                section.add_new_line_of_input_submit();
                self.write_buffer("\n\n", false, OUTPUT_NORMAL)?;
            } else {
                self.new_line(1)?;
                self.write_buffer("\n", false, OUTPUT_NORMAL)?;
            }
        }

        Ok(answer)
    }

    /// `newLine($count)`.
    pub fn new_line(&mut self, count: usize) -> Result<()> {
        // OutputStyle::newLine()
        self.output
            .write_messages(&["\n".repeat(count).as_str()], false, OUTPUT_NORMAL)?;
        self.write_buffer(&"\n".repeat(count), false, OUTPUT_NORMAL)
    }

    /// `writeBuffer($message, $newLine, $type)`.
    fn write_buffer(&mut self, message: &str, newline: bool, kind: i64) -> Result<()> {
        self.buffered_output
            .set_verbosity(self.output.get_verbosity());
        self.buffered_output
            .write_messages(&[message], newline, kind)
    }

    /// The last bytes written (PHP keeps them in `$bufferedOutput`), by which
    /// the next block knows how many blank lines come before it. A style made
    /// later on the same output can go on from them with
    /// [`Self::set_last_written`], as PHP's one object does.
    pub fn last_written(&mut self) -> Vec<u8> {
        self.buffered_output.peek()
    }

    /// Goes on as if `bytes` had been written last.
    pub fn set_last_written(&mut self, bytes: &[u8]) {
        self.buffered_output.replace(bytes);
    }

    /// `getErrorStyle()`: a new style on the error output of a
    /// `ConsoleOutputInterface`, on the same output otherwise.
    pub fn get_error_style(self) -> Result<Self> {
        let (input, output, dispatcher) = (self.input, self.output, self.dispatcher);
        if output.has_error_output() {
            let error_output = output
                .get_error_output()
                .ok_or_else(|| ConsoleError::Runtime("The error output went away.".to_owned()))?;
            return Ok(SymfonyStyle::new(input, error_output)?.with_dispatcher(dispatcher));
        }
        Ok(SymfonyStyle::new(input, output)?.with_dispatcher(dispatcher))
    }

    /// `$io = new SymfonyStyle($input, $output); $errorIo =
    /// $io->getErrorStyle();`, for a command that writes to both.
    pub fn with_error_style(
        input: &'a Input,
        output: &'a mut dyn OutputInterface,
    ) -> Result<StyleWithErrorStyle<'a>> {
        if output.has_error_output() {
            let (output, error_output) = output
                .split_error_output()
                .ok_or_else(|| ConsoleError::Runtime("The error output went away.".to_owned()))?;
            return Ok(StyleWithErrorStyle {
                io: SymfonyStyle::new(input, output)?,
                error_io: Some(SymfonyStyle::new(input, error_output)?),
            });
        }
        Ok(StyleWithErrorStyle {
            io: SymfonyStyle::new(input, output)?,
            error_io: None,
        })
    }

    /// `createTable()`: a Table on the decorated output, in the
    /// symfony-style-guide style with `<info>` headers.
    pub fn create_table(&mut self) -> Result<Table<'_>> {
        let mut style = Table::get_style_definition("symfony-style-guide")?;
        style.set_cell_header_format("<info>%s</info>");
        let mut table = match self.output.section()? {
            Some(section) => Table::new(self.table_section.insert(section)),
            None => Table::new(&mut *self.output),
        };
        table.set_table_style(style);
        Ok(table)
    }

    /// `progressStart($max, $format)`.
    pub fn progress_start(&mut self, max: i64, format: Option<&str>) -> Result<()> {
        let mut progress_bar = self.create_progress_bar(max, format)?;
        let started = progress_bar.start(None, 0);
        self.progress_bar = Some(progress_bar);
        started?;
        self.flush_progress()
    }

    /// `progressAdvance($step)`.
    pub fn progress_advance(&mut self, step: i64) -> Result<()> {
        self.get_progress_bar()?.advance(step)?;
        self.flush_progress()
    }

    /// `progressFinish()`.
    pub fn progress_finish(&mut self) -> Result<()> {
        self.get_progress_bar()?.finish()?;
        self.flush_progress()?;
        self.new_line(2)?;
        self.progress_bar = None;
        Ok(())
    }

    /// `createProgressBar($max, $format)`. What the bar writes reaches the
    /// output at the style's next write or progress call, or at
    /// [`flush_progress`](Self::flush_progress).
    pub fn create_progress_bar(&mut self, max: i64, format: Option<&str>) -> Result<ProgressBar> {
        // OutputStyle::createProgressBar(): new ProgressBar($this->output, $max)
        let output = self.progress_output()?;
        let mut progress_bar = ProgressBar::new(
            output,
            max,
            ProgressBar::DEFAULT_MIN_SECONDS_BETWEEN_REDRAWS,
        );

        // '\\' !== \DIRECTORY_SEPARATOR: always true here
        progress_bar.set_empty_bar_character("░"); // light shade character \u2591
        progress_bar.set_progress_character("");
        progress_bar.set_bar_character("▓"); // dark shade character \u2593

        if let Some(format) = format {
            progress_bar.set_format(format);
        }

        Ok(progress_bar)
    }

    /// `progressIterate($iterable, $max, $format)`.
    pub fn progress_iterate<I: IntoIterator>(
        &mut self,
        iterable: I,
        max: Option<i64>,
        format: Option<&str>,
    ) -> Result<ProgressIterate<'_, 'a, I::IntoIter>> {
        let inner = self
            .create_progress_bar(0, format)?
            .into_iterate(iterable, max);
        Ok(ProgressIterate {
            style: self,
            inner,
            done: false,
        })
    }

    /// Writes to the output what the style's progress bars wrote.
    pub fn flush_progress(&mut self) -> Result<()> {
        let Some(buffer) = &self.progress_buffer else {
            return Ok(());
        };
        let bytes = std::mem::take(
            &mut buffer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .sink_mut()
                .0,
        );
        if bytes.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&bytes);
        self.progress_target()?
            .write_messages(&[&text], false, OUTPUT_RAW)
    }

    /// `getProgressBar()`.
    fn get_progress_bar(&mut self) -> Result<&mut ProgressBar> {
        self.progress_bar
            .as_mut()
            .ok_or_else(|| ConsoleError::Runtime("The ProgressBar is not started.".to_owned()))
    }

    /// The output a progress bar writes to: `$output instanceof
    /// ConsoleOutputInterface ? $output->getErrorOutput() : $output`.
    fn progress_target(&mut self) -> Result<&mut dyn OutputInterface> {
        if self.output.has_error_output() {
            return self
                .output
                .get_error_output()
                .ok_or_else(|| ConsoleError::Runtime("The error output went away.".to_owned()));
        }
        Ok(&mut *self.output)
    }

    /// The output for a new progress bar: the section itself, or the
    /// style's buffer with the settings of the bar's output.
    fn progress_output(&mut self) -> Result<SharedOutput> {
        if let Some(section) = self.output.as_section() {
            let section: SharedOutputRef = Arc::new(Mutex::new(section.handle()));
            return Ok(SharedOutput::new(section));
        }
        self.flush_progress()?;
        let target = self.progress_target()?;
        let formatter = target.get_formatter().clone();
        let buffer = Arc::new(Mutex::new(Output::with_sink(
            Pending::default(),
            Some(target.get_verbosity()),
            target.is_decorated(),
            Some(formatter),
        )));
        self.progress_buffer = Some(Arc::clone(&buffer));
        let buffer: SharedOutputRef = buffer;
        Ok(SharedOutput::new(buffer))
    }

    /// `tree($nodes, $root)`.
    pub fn tree(&mut self, nodes: &PhpArray, root: &str) -> Result<()> {
        self.create_tree(nodes, root)?.render()
    }

    /// `createTree($nodes, $root)`.
    pub fn create_tree(&mut self, nodes: &PhpArray, root: &str) -> Result<TreeHelper<'_>> {
        let output: TreeOutput<'_> = if let Some(section) = self.output.section()? {
            section.into()
        } else {
            let output: &mut dyn OutputInterface = &mut *self.output;
            output.into()
        };

        Ok(TreeHelper::create_tree(
            output,
            Some(TreeNode::new(root)),
            nodes,
            Some(TreeStyle::default()),
        ))
    }

    /// `autoPrependBlock()`.
    #[expect(
        clippy::naive_bytecount,
        reason = "short slices; no bytecount dependency"
    )]
    fn auto_prepend_block(&mut self) -> Result<()> {
        let fetched = self.buffered_output.fetch();
        let chars = &fetched[fetched.len().saturating_sub(2)..];
        if chars.is_empty() {
            // empty history, so we should start with a new line.
            return self.new_line(1);
        }
        // Prepend new line for each non LF chars (This means no blank line was output before)
        let newlines = chars.iter().filter(|&&b| b == b'\n').count();
        self.new_line(2 - newlines)
    }

    /// `autoPrependText()`.
    fn auto_prepend_text(&mut self) -> Result<()> {
        let fetched = self.buffered_output.fetch();
        // Prepend new line if last char isn't EOL:
        let truthy = !fetched.is_empty() && fetched.as_slice() != b"0";
        if truthy && !fetched.ends_with(b"\n") {
            self.new_line(1)?;
        }
        Ok(())
    }

    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn width_without_decoration(&mut self, text: &str) -> Result<i64> {
        Ok(Helper::width(&Helper::remove_decoration(
            self.output.get_formatter(),
            text,
        )?) as i64)
    }

    /// `createBlock($messages, $type, $style, $prefix, $padding, $escape)`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    fn create_block(
        &mut self,
        messages: &[&str],
        kind: Option<&str>,
        style: Option<&str>,
        prefix: &str,
        padding: bool,
        escape: bool,
    ) -> Result<Vec<String>> {
        let mut indent_length = 0;
        let prefix_length = self.width_without_decoration(prefix)?;
        let mut lines: Vec<String> = Vec::new();
        let kind = kind.map(|k| format!("[{k}] "));
        let line_indentation = if let Some(kind) = &kind {
            indent_length = Helper::width(kind) as i64;
            " ".repeat(indent_length as usize)
        } else {
            String::new()
        };

        // wrap and add newlines for each element
        let output_wrapper = OutputWrapper::new(false);
        for (key, message) in messages.iter().enumerate() {
            let mut message = if escape {
                OutputFormatter::escape(message)
            } else {
                (*message).to_owned()
            };
            message = message.replace("\r\n", "\n");
            let wrapped = output_wrapper.wrap(
                &message,
                self.line_length - prefix_length - indent_length,
                "\n",
            )?;
            lines.extend(wrapped.split('\n').map(str::to_owned));

            if messages.len() > 1 && key < messages.len() - 1 {
                lines.push(String::new());
            }
        }

        let mut first_line_index = 0;
        if padding && self.output.is_decorated() {
            first_line_index = 1;
            lines.insert(0, String::new());
            lines.push(String::new());
        }

        let decorated = self.output.is_decorated();
        for (i, line) in lines.iter_mut().enumerate() {
            if let Some(kind) = &kind {
                *line = if first_line_index == i {
                    format!("{kind}{line}")
                } else {
                    format!("{line_indentation}{line}")
                };
            }

            *line = format!("{prefix}{line}");
            let undecorated = Helper::remove_decoration(self.output.get_formatter(), line)?;
            let padding_length = (self.line_length - Helper::width(&undecorated) as i64).max(0);

            // ECH paints the trailing cells with the current background and CUF moves the cursor past
            // them without writing characters, so most terminals trim them when copying the selection.
            if truthy(style) && decorated && padding_length > 0 {
                let _ = write!(line, "\x1b[{padding_length}X\x1b[{padding_length}C");
            } else {
                line.push_str(&" ".repeat(padding_length as usize));
            }

            if let Some(style) = style.filter(|s| truthy(Some(s))) {
                *line = format!(
                    "<{style}>{}</>",
                    OutputFormatter::escape_trailing_backslash(line)
                );
            }
        }

        Ok(lines)
    }

    /// `createOutlineBlock($messages, $type, $style, $padding, $escape)`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    fn create_outline_block(
        &mut self,
        messages: &[&str],
        kind: Option<&str>,
        style: Option<&str>,
        padding: bool,
        escape: bool,
    ) -> Result<Vec<String>> {
        // Line format: ' │ '(3) + content($contentWidth) + ' │'(2) = lineLength
        let content_width = self.line_length - 5;

        let mut lines: Vec<String> = Vec::new();
        let output_wrapper = OutputWrapper::new(false);
        for (key, message) in messages.iter().enumerate() {
            let mut message = if escape {
                OutputFormatter::escape(message)
            } else {
                (*message).to_owned()
            };
            message = message.replace("\r\n", "\n");
            let wrapped = output_wrapper.wrap(&message, content_width, "\n")?;
            lines.extend(wrapped.split('\n').map(str::to_owned));

            if messages.len() > 1 && key < messages.len() - 1 {
                lines.push(String::new());
            }
        }

        if padding {
            lines.insert(0, String::new());
            lines.push(String::new());
        }

        let styled = |line: String| match style.filter(|s| truthy(Some(s))) {
            Some(style) => sprintf_s("<%s>%s</>", &[style, &line]),
            None => Ok(line),
        };

        let mut result = Vec::with_capacity(lines.len() + 2);

        // Top border: ' ┌─ Type ────┐' or ' ┌────┐' when no type
        let top = match kind {
            Some(kind) => format!(
                " ┌─ {kind} {}┐",
                "─".repeat((self.line_length - 6 - Helper::width(kind) as i64).max(0) as usize)
            ),
            None => format!(" ┌{}┐", "─".repeat((self.line_length - 3).max(0) as usize)),
        };
        result.push(styled(top)?);

        for line in lines {
            let line_content_width = self.width_without_decoration(&line)?;
            let padded = format!(
                "{line}{}",
                " ".repeat((content_width - line_content_width).max(0) as usize)
            );
            result.push(match style.filter(|s| truthy(Some(s))) {
                Some(style) => format!(
                    "<{style}> │ </>{}<{style}> │</>",
                    OutputFormatter::escape_trailing_backslash(&padded)
                ),
                None => format!(" │ {padded} │"),
            });
        }

        let border_dashes = "─".repeat((self.line_length - 3).max(0) as usize);
        result.push(styled(format!(" └{border_dashes}┘"))?);

        Ok(result)
    }
}

impl OutputInterface for SymfonyStyle<'_> {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        self.write_all(messages, newline, options)
    }

    fn set_verbosity(&mut self, level: i64) {
        self.output.set_verbosity(level);
    }

    fn get_verbosity(&self) -> i64 {
        self.output.get_verbosity()
    }

    fn set_decorated(&mut self, decorated: bool) {
        self.output.set_decorated(decorated);
    }

    fn is_decorated(&self) -> bool {
        self.output.is_decorated()
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.output.set_formatter(formatter);
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        self.output.get_formatter()
    }

    fn is_silent(&self) -> bool {
        self.output.is_silent()
    }

    fn is_quiet(&self) -> bool {
        self.output.is_quiet()
    }

    fn is_verbose(&self) -> bool {
        self.output.is_verbose()
    }

    fn is_very_verbose(&self) -> bool {
        self.output.is_very_verbose()
    }

    fn is_debug(&self) -> bool {
        self.output.is_debug()
    }

    fn as_symfony_style(&mut self) -> Option<&mut dyn StyleInterface> {
        Some(self)
    }
}

impl StyleInterface for SymfonyStyle<'_> {
    fn new_line(&mut self, count: usize) -> Result<()> {
        SymfonyStyle::new_line(self, count)
    }

    fn error(&mut self, messages: &[&str]) -> Result<()> {
        SymfonyStyle::error(self, messages)
    }

    fn warning(&mut self, messages: &[&str]) -> Result<()> {
        SymfonyStyle::warning(self, messages)
    }
}

/// The item of a `listing()` with its next lines indented. When they are
/// all indented already, the item is kept as it is.
fn indent_next_lines(element: &str) -> String {
    // \S after the line break, and not the end of the item
    let is_space = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c);
    let mut lines = element.split('\n');
    let first = lines.next().unwrap_or_default().to_owned();
    if !lines
        .clone()
        .any(|line| line.as_bytes().first().is_some_and(|&c| !is_space(c)))
    {
        return element.to_owned();
    }
    lines.fold(first, |mut text, line| {
        text.push('\n');
        if !line.is_empty() && !line.starts_with('\r') {
            text.push_str("   ");
        }
        text.push_str(line);
        text
    })
}
