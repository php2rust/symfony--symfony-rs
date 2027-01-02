//! Port of Symfony\Component\Console\Output\ConsoleSectionOutput.php: a
//! part of the terminal that can be cleared and rewritten on its own.
//!
//! PHP's sections share a stream resource and an array of sections by
//! reference. Here the stream is a [`SharedStream`] and the array a
//! [`Sections`] handle: each section keeps its content, line count and
//! maximum height there, where the sections written before it read them
//! (`popStreamContentUntilCurrentSection()`), newest first as
//! `array_unshift()` puts them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Output/ConsoleSectionOutput.php

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use unicode_segmentation::UnicodeSegmentation;

use super::output::{Output, OutputInterface, Sink, write_message};
use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;
use crate::helper::helper::Helper;
use crate::terminal::Terminal;

/// `PHP_EOL` on Linux.
const EOL: &str = "\n";

/// A stream resource that several outputs write to.
pub type SharedStream = Arc<Mutex<dyn Write + Send>>;

/// What a section keeps that the other sections read.
#[derive(Debug, Default)]
struct SectionState {
    id: usize,
    /// `$content`.
    content: Vec<String>,
    /// `$lines`.
    lines: i64,
    /// `$maxHeight`.
    max_height: i64,
}

impl SectionState {
    /// `getContent()`.
    fn get_content(&self) -> String {
        self.content.concat()
    }

    /// `getVisibleContent()`.
    fn get_visible_content(&self) -> String {
        if 0 == self.max_height {
            return self.get_content();
        }
        let max_height = usize::try_from(self.max_height).unwrap_or(0);
        let start = self.content.len().saturating_sub(max_height);
        self.content[start..].concat()
    }
}

/// The `array &$sections` the sections of one output share.
#[derive(Debug, Clone, Default)]
pub struct Sections(Arc<Mutex<Vec<SectionState>>>);

impl Sections {
    fn lock(&self) -> MutexGuard<'_, Vec<SectionState>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `count($sections)`.
    pub fn count(&self) -> usize {
        self.lock().len()
    }
}

/// The parent `StreamOutput`'s `doWrite()`.
struct SectionStream(SharedStream);

impl Sink for SectionStream {
    fn do_write(&mut self, message: &str, newline: bool) {
        let mut stream = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        write_message(&mut *stream, message, newline);
    }
}

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

/// `ConsoleSectionOutput`.
pub struct ConsoleSectionOutput {
    id: usize,
    output: Output<SectionStream>,
    stream: SharedStream,
    sections: Sections,
    terminal: Terminal,
}

impl ConsoleSectionOutput {
    /// `new ConsoleSectionOutput($stream, $sections, $verbosity,
    /// $decorated, $formatter)`.
    pub fn new(
        stream: SharedStream,
        sections: &Sections,
        verbosity: i64,
        decorated: bool,
        formatter: OutputFormatter,
    ) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        sections.lock().insert(
            0,
            SectionState {
                id,
                ..SectionState::default()
            },
        );
        Self {
            id,
            output: Output::with_sink(
                SectionStream(Arc::clone(&stream)),
                Some(verbosity),
                decorated,
                Some(formatter),
            ),
            stream,
            sections: sections.clone(),
            terminal: Terminal,
        }
    }

    /// A second handle on this section, as when two PHP variables hold one
    /// section object: both write the same lines.
    #[must_use]
    pub fn handle(&mut self) -> Self {
        let formatter = self.output.get_formatter().clone();
        Self {
            id: self.id,
            output: Output::with_sink(
                SectionStream(Arc::clone(&self.stream)),
                Some(self.output.get_verbosity()),
                self.output.is_decorated(),
                Some(formatter),
            ),
            stream: Arc::clone(&self.stream),
            sections: self.sections.clone(),
            terminal: Terminal,
        }
    }

    /// `getStream()`.
    pub fn get_stream(&self) -> SharedStream {
        Arc::clone(&self.stream)
    }

    /// Runs `f` on this section's state.
    fn with_state<R>(&self, f: impl FnOnce(&mut SectionState) -> R) -> R {
        let mut sections = self.sections.lock();
        match sections.iter_mut().find(|s| s.id == self.id) {
            Some(state) => f(state),
            None => f(&mut SectionState::default()),
        }
    }

    /// `parent::doWrite($message, $newline)`.
    fn parent_do_write(&mut self, message: &str, newline: bool) {
        self.output.sink_mut().do_write(message, newline);
    }

    /// `setMaxHeight($maxHeight)`.
    pub fn set_max_height(&mut self, max_height: i64) {
        // when changing max height, clear output of current section and redraw again with the new height
        let (previous_max_height, lines) = self.with_state(|s| {
            let previous = s.max_height;
            s.max_height = max_height;
            (previous, s.lines)
        });
        let existing_content =
            self.pop_stream_content_until_current_section(if previous_max_height != 0 {
                previous_max_height.min(lines)
            } else {
                lines
            });

        let visible = self.get_visible_content();
        self.parent_do_write(&visible, !visible.is_empty() && !visible.ends_with(EOL));
        self.parent_do_write(&existing_content, false);
    }

    /// `clear($lines)`.
    pub fn clear(&mut self, lines: Option<i64>) {
        if self.with_state(|s| s.content.is_empty())
            || !self.is_decorated()
            || lines.is_some_and(|lines| lines <= 0)
        {
            return;
        }

        let width = self.terminal.get_width();
        let (lines, previous_lines, max_height) = self.with_state(|s| {
            let lines = if let Some(lines) = lines.filter(|&l| l != 0) {
                let keep = s
                    .content
                    .len()
                    .saturating_sub(usize::try_from(lines).unwrap_or(0));
                let removed = s.content.split_off(keep);
                lines
                    + removed
                        .iter()
                        .map(|line| get_display_height(line, width) - 1)
                        .sum::<i64>()
            } else {
                s.content.clear();
                s.lines
            };

            let previous_lines = s.lines;

            // callers may ask to clear more lines than this section tracks (e.g. ProgressBar
            // counts "\n"-separated lines while addContent() splits on PHP_EOL), so keep the
            // counter from going negative, which would break the max-height bookkeeping
            s.lines = (s.lines - lines).max(0);
            (lines, previous_lines, s.max_height)
        });

        if max_height != 0 && previous_lines > max_height {
            // the section was scrolled: redraw it to show the lines that are visible again
            let erased = self.pop_stream_content_until_current_section(max_height);
            let visible = self.get_visible_content();
            self.parent_do_write(&visible, false);
            self.parent_do_write(&erased, false);

            return;
        }

        let erased = self.pop_stream_content_until_current_section(if max_height != 0 {
            max_height.min(lines)
        } else {
            lines
        });
        self.parent_do_write(&erased, false);
    }

    /// `overwrite($message)`.
    ///
    /// # Errors
    ///
    /// What the formatter throws.
    pub fn overwrite(&mut self, message: &[&str]) -> Result<()> {
        if self.with_state(|s| s.content.is_empty()) || !self.is_decorated() {
            return self.write_messages(message, true, 0);
        }

        // Replace own content and write everything in a single cursor-up + erase
        // pass, to avoid the flicker (and the line-eating artifacts on some
        // terminals) caused by calling clear() then writeln() back-to-back.
        let (lines_cleared, max_height) = self.with_state(|s| {
            let lines = s.lines;
            s.content.clear();
            s.lines = 0;
            (lines, s.max_height)
        });

        for line in message {
            let formatted = self.output.get_formatter().format(Some(line))?;
            self.add_content(&formatted, true);
        }

        let erased_content = self.pop_stream_content_until_current_section(if max_height != 0 {
            max_height.min(lines_cleared)
        } else {
            lines_cleared
        });

        let visible = self.get_visible_content();
        self.parent_do_write(&visible, false);
        self.parent_do_write(&erased_content, false);
        Ok(())
    }

    /// `getContent()`.
    pub fn get_content(&self) -> String {
        self.with_state(|s| s.get_content())
    }

    /// `getVisibleContent()`.
    pub fn get_visible_content(&self) -> String {
        self.with_state(|s| s.get_visible_content())
    }

    /// `addContent($input, $newline)`: the number of lines added.
    pub fn add_content(&mut self, input: &str, newline: bool) -> i64 {
        let width = self.terminal.get_width();
        let lines: Vec<&str> = input.split(EOL).collect();
        let mut lines_added = 0;
        let count = lines.len() - 1;
        for (i, line) in lines.iter().enumerate() {
            let mut line_content = (*line).to_owned();
            // re-add the line break (that has been removed in the above `explode()` for
            // - every line that is not the last line
            // - if $newline is required, also add it to the last line
            if i < count || newline {
                line_content.push_str(EOL);
            }

            // skip line if there is no text (or newline for that matter)
            if line_content.is_empty() {
                continue;
            }

            // For the first line, check if the previous line (last entry of `$this->content`)
            // needs to be continued (i.e. does not end with a line break).
            let last_line = self.with_state(|s| s.content.last().cloned());
            match last_line {
                Some(last_line) if 0 == i && !last_line.ends_with(EOL) => {
                    // deduct the line count of the previous line
                    let deducted = get_display_height(&last_line, width);
                    // concatenate previous and new line
                    line_content = last_line + &line_content;
                    let content = line_content.clone();
                    // replace last entry of `$this->content` with the new expanded line
                    self.with_state(|s| {
                        s.lines -= deducted;
                        if let Some(last) = s.content.last_mut() {
                            *last = content;
                        }
                    });
                }
                _ => {
                    // otherwise just add the new content
                    let content = line_content.clone();
                    self.with_state(|s| s.content.push(content));
                }
            }

            lines_added += get_display_height(&line_content, width);
        }

        self.with_state(|s| s.lines += lines_added);

        lines_added
    }

    /// `addNewLineOfInputSubmit()`.
    pub fn add_new_line_of_input_submit(&mut self) {
        self.with_state(|s| {
            s.content.push(EOL.to_owned());
            s.lines += 1;
        });
    }

    /// `doWrite($message, $newline)`.
    fn do_write(&mut self, message: &str, newline: bool) {
        let mut message = message;
        let mut newline = newline;
        // Simulate newline behavior for consistent output formatting, avoiding extra logic
        if !newline && let Some(stripped) = message.strip_suffix(EOL) {
            message = stripped;
            newline = true;
        }

        if !self.is_decorated() {
            self.parent_do_write(message, newline);

            return;
        }

        if message.is_empty() && !newline {
            return;
        }

        // Check if the previous line (last entry of `$this->content`) needs to be continued
        // (i.e. does not end with a line break). In which case, it needs to be erased first.
        let (last_line, previous_lines) =
            self.with_state(|s| (s.content.last().cloned().unwrap_or_default(), s.lines));
        let delete_last_line = !last_line.is_empty() && !last_line.ends_with(EOL);
        let lines_to_clear = if delete_last_line {
            get_display_height(&last_line, self.terminal.get_width())
        } else {
            0
        };

        self.add_content(message, newline);

        let (lines, max_height) = self.with_state(|s| (s.lines, s.max_height));
        if max_height > 0 && lines > max_height {
            // on overflow, clear the lines displayed so far and redraw the section (to remove the first lines)
            let erased_content =
                self.pop_stream_content_until_current_section(max_height.min(previous_lines));
            let visible = self.get_visible_content();
            self.parent_do_write(&visible, !visible.ends_with(EOL));
            self.parent_do_write(&erased_content, false);

            return;
        }

        let erased_content = self.pop_stream_content_until_current_section(lines_to_clear);

        // if the last line was removed, re-print its content together with the new content.
        // otherwise, just print the new content.
        if delete_last_line {
            self.parent_do_write(&format!("{last_line}{message}"), true);
        } else {
            self.parent_do_write(message, true);
        }
        self.parent_do_write(&erased_content, false);
    }

    /// `popStreamContentUntilCurrentSection($numberOfLinesToClearFromCurrentSection)`.
    fn pop_stream_content_until_current_section(
        &mut self,
        number_of_lines_to_clear_from_current_section: i64,
    ) -> String {
        let mut number_of_lines_to_clear = number_of_lines_to_clear_from_current_section;
        let mut erased_content = Vec::new();

        for section in self.sections.lock().iter() {
            if section.id == self.id {
                break;
            }

            number_of_lines_to_clear += if section.max_height != 0 {
                section.lines.min(section.max_height)
            } else {
                section.lines
            };
            let mut section_content = section.get_visible_content();
            if !section_content.is_empty() {
                if !section_content.ends_with(EOL) {
                    section_content.push_str(EOL);
                }
                erased_content.push(section_content);
            }
        }

        if number_of_lines_to_clear > 0 {
            // move cursor up n lines
            self.parent_do_write(&format!("\x1b[{number_of_lines_to_clear}A"), false);
            // erase to end of screen
            self.parent_do_write("\x1b[0J", false);
        }

        erased_content.reverse();
        erased_content.concat()
    }
}

/// `getDisplayHeight($line, $width)`: the number of rows of the terminal
/// that a line takes.
fn get_display_height(line: &str, width: i64) -> i64 {
    let Some(width) = usize::try_from(width).ok().filter(|&width| width > 0) else {
        return 1;
    };

    // the line break must not count as a column, or a line as wide as the terminal would count as two
    let line = line.strip_suffix(EOL).unwrap_or(line);

    // formatting the line again would remove literal tags, so only the ANSI sequences are removed
    let line = Helper::remove_ansi_sequences(line);
    let line_width = Helper::width(&line.replace('\t', "        "));

    if line_width <= width || line.bytes().all(|b| b.is_ascii() && b != b'\t') {
        return i64::try_from(line_width.div_ceil(width).max(1)).unwrap_or(i64::MAX);
    }

    // a wide character that does not fit at the end of a row is moved to the next one
    let mut rows = 1;
    let mut column = 0;
    for char in line.graphemes(true) {
        if char == "\t" {
            // a tab moves the cursor to the next multiple of 8 columns, but never past the last column
            column = (column - column % 8 + 8).min(width - 1);
            continue;
        }

        let char_width = Helper::width(char);
        if column + char_width > width {
            rows += 1;
            column = 0;
        }
        column += char_width;
    }

    rows
}

impl OutputInterface for ConsoleSectionOutput {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        for message in self.output.format_messages(messages, options)? {
            self.do_write(&message, newline);
        }
        Ok(())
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

    fn as_section(&mut self) -> Option<&mut ConsoleSectionOutput> {
        Some(self)
    }
}
