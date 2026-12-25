//! Port of Symfony\Component\Console\Helper\ProgressBar.php: a progress
//! bar, drawn again on each step.
//!
//! The bar writes to a [`SharedOutput`], since PHP shares the output
//! object between the bar and its caller. PHP's static state is kept per
//! thread (each Rust test runs on its own thread, as each PHP test runs
//! after the last one): the format and placeholder definitions,
//! `self::$activeInstances` (a `WeakMap`: a bar that is dropped is no
//! longer active) and `self::$pausedCount`. What the other bars read for
//! the OSC 9;4 taskbar progress (`writeOscProgress()`) lives in a shared
//! [`Osc`] cell, which the active list holds weakly.
//!
//! `time()` and `microtime(true)` are php-value's clock, which a test mocks
//! as symfony/phpunit-bridge's `ClockMock` does for `time-sensitive` tests.
//! `memory_get_usage(true)` has no Rust equivalent and reports 0, as
//! symfony-stopwatch's default host does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/ProgressBar.php

use std::borrow::BorrowMut;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

use fancy_regex::Regex;
use php2rs_compatibility_tools::value::clock;
use php2rs_compatibility_tools::value::numeric::float_to_string;

use super::helper::Helper;
use super::table_style::PadType;
use crate::cursor::Cursor;
use crate::exception::{ConsoleError, Result};
use crate::output::output::{
    OutputInterface, VERBOSITY_DEBUG, VERBOSITY_QUIET, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use crate::output::shared_output::SharedOutput;
use crate::php::str_pad;
use crate::terminal::Terminal;

pub const FORMAT_VERBOSE: &str = "verbose";
pub const FORMAT_VERY_VERBOSE: &str = "very_verbose";
pub const FORMAT_DEBUG: &str = "debug";
pub const FORMAT_NORMAL: &str = "normal";

const FORMAT_VERBOSE_NOMAX: &str = "verbose_nomax";
const FORMAT_VERY_VERBOSE_NOMAX: &str = "very_verbose_nomax";
const FORMAT_DEBUG_NOMAX: &str = "debug_nomax";
const FORMAT_NORMAL_NOMAX: &str = "normal_nomax";

/// `callable(ProgressBar, OutputInterface): string`. A PHP formatter may
/// return an int or a float; here it gives the PHP string of it.
pub type PlaceholderFormatter =
    Arc<dyn Fn(&ProgressBar, &mut dyn OutputInterface) -> Result<String> + Send + Sync>;

/// What `writeOscProgress()` reads of a bar, shared with the list of
/// active bars.
struct Osc {
    output: SharedOutput,
    /// `$this->max`.
    max: Option<i64>,
    /// `$this->percent`.
    percent: f64,
    /// `$oscProgressState`.
    state: Option<i64>,
    /// `$oscProgressPercent`.
    written_percent: Option<i64>,
}

type OscRef = Arc<Mutex<Osc>>;

fn lock(osc: &OscRef) -> std::sync::MutexGuard<'_, Osc> {
    osc.lock().unwrap_or_else(PoisonError::into_inner)
}

thread_local! {
    /// `self::$formatters`.
    static FORMATTERS: RefCell<Option<HashMap<String, PlaceholderFormatter>>> =
        const { RefCell::new(None) };
    /// `self::$formats`.
    static FORMATS: RefCell<Option<HashMap<String, String>>> = const { RefCell::new(None) };
    /// `self::$activeInstances`.
    static ACTIVE_INSTANCES: RefCell<Vec<Weak<Mutex<Osc>>>> = const { RefCell::new(Vec::new()) };
    /// `self::$pausedCount`.
    static PAUSED_COUNT: Cell<i64> = const { Cell::new(0) };
}

/// The bars that are still active (and alive).
fn active_instances() -> Vec<OscRef> {
    ACTIVE_INSTANCES.with(|active| {
        let mut active = active.borrow_mut();
        active.retain(|weak| weak.strong_count() > 0);
        active.iter().filter_map(Weak::upgrade).collect()
    })
}

/// `count(self::$activeInstances ?? [])`.
fn active_count() -> usize {
    active_instances().len()
}

/// `self::$activeInstances[$this] = true`.
fn activate(osc: &OscRef) {
    ACTIVE_INSTANCES.with(|active| {
        let mut active = active.borrow_mut();
        if !active
            .iter()
            .any(|weak| std::ptr::eq(weak.as_ptr(), Arc::as_ptr(osc)))
        {
            active.push(Arc::downgrade(osc));
        }
    });
}

/// `unset(self::$activeInstances[$this])`.
fn deactivate(osc: &OscRef) {
    ACTIVE_INSTANCES.with(|active| {
        active
            .borrow_mut()
            .retain(|weak| !std::ptr::eq(weak.as_ptr(), Arc::as_ptr(osc)));
    });
}

/// `writeOscProgress()`.
fn write_osc_progress(osc: &OscRef) -> Result<()> {
    let count = active_count();
    let mut osc = lock(osc);
    if !osc.output.with(|output| output.is_decorated()) {
        return Ok(());
    }

    let (mut state, mut percent) = match osc.max {
        None => (3, 0),
        Some(_) => (1, percent_of(osc.percent)),
    };

    if 1 == state && count > 1 {
        // Multiple active determinate bars: collapse to indeterminate so the taskbar
        // doesn't flicker between unrelated percentages from each bar.
        state = 3;
        percent = 0;
    }

    if PAUSED_COUNT.get() > 0 {
        state = 4;
    }

    if osc.state == Some(state) && osc.written_percent == Some(percent) {
        return Ok(());
    }

    osc.state = Some(state);
    osc.written_percent = Some(percent);

    write_osc_raw(&osc.output, &format!("\x1b]9;4;{state};{percent}\x1b\\"))
}

/// `(int) floor(max(0.0, min(1.0, $this->percent)) * 100)`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's (int) cast of a float in [0, 100]"
)]
fn percent_of(percent: f64) -> i64 {
    (percent.clamp(0.0, 1.0) * 100.0).floor() as i64
}

/// `writeOscProgressReset()`.
fn write_osc_progress_reset(osc: &OscRef) -> Result<()> {
    let output = {
        let mut osc = lock(osc);
        if osc.state.is_none() {
            return Ok(());
        }
        osc.state = None;
        osc.written_percent = None;
        osc.output.clone()
    };

    let active = active_instances();
    if !active.is_empty() {
        // Other bars still active: let them re-evaluate their state instead of clearing the taskbar.
        for bar in &active {
            write_osc_progress(bar)?;
        }
        return Ok(());
    }

    if output.with(|output| output.is_decorated()) {
        write_osc_raw(&output, "\x1b]9;4;0;0\x1b\\")?;
    }
    Ok(())
}

/// `writeOscRaw($bytes)`.
fn write_osc_raw(output: &SharedOutput, bytes: &str) -> Result<()> {
    output.with(|output| {
        // OSC sequences address the terminal (taskbar progress) and have no display width.
        // For ConsoleSectionOutput, bypass section content tracking so line counting stays correct.
        if let Some(section) = output.as_section() {
            let stream = section.get_stream();
            let mut stream = stream.lock().unwrap_or_else(PoisonError::into_inner);
            // fwrite(): a failed write is silent.
            let _ = stream.write_all(bytes.as_bytes());
            let _ = stream.flush();
            return Ok(());
        }
        output.write(bytes)
    })
}

/// `memory_get_usage(true)`: Rust has no such figure.
pub(super) const fn memory_get_usage() -> i64 {
    0
}

/// Where the maximum of a bar comes from (`$maxInferred`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MaxSource {
    Given,
    /// `iterate()` or `finish()` found it.
    Inferred,
}

/// `ProgressBar`.
pub struct ProgressBar {
    bar_width: i64,
    bar_char: Option<String>,
    empty_bar_char: String,
    progress_char: String,
    format: Option<String>,
    internal_format: Option<String>,
    redraw_freq: Option<i64>,
    write_count: i64,
    last_write_time: f64,
    min_seconds_between_redraws: f64,
    max_seconds_between_redraws: f64,
    output: SharedOutput,
    step: i64,
    starting_step: i64,
    max: Option<i64>,
    start_time: i64,
    step_width: i64,
    percent: f64,
    messages: HashMap<String, String>,
    overwrite: bool,
    terminal: Terminal,
    previous_message: Option<String>,
    last_drawn_step: i64,
    last_drawn_max: Option<i64>,
    max_source: MaxSource,
    placeholders: HashMap<String, PlaceholderFormatter>,
    osc: OscRef,
}

impl std::fmt::Debug for ProgressBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProgressBar")
            .field("step", &self.step)
            .field("max", &self.max)
            .field("percent", &self.percent)
            .finish_non_exhaustive()
    }
}

impl ProgressBar {
    /// `new ProgressBar($output, $max, $minSecondsBetweenRedraws)`: `$max`
    /// 0 if unknown; `$minSecondsBetweenRedraws` is `1 / 25` by default.
    pub fn new(output: SharedOutput, max: i64, min_seconds_between_redraws: f64) -> Self {
        let decorated = output.with(|output| output.is_decorated());
        let mut bar = Self {
            bar_width: 28,
            bar_char: None,
            empty_bar_char: "-".to_owned(),
            progress_char: ">".to_owned(),
            format: None,
            internal_format: None,
            redraw_freq: Some(1),
            write_count: 0,
            last_write_time: 0.0,
            min_seconds_between_redraws: 0.0,
            max_seconds_between_redraws: 1.0,
            output: output.clone(),
            step: 0,
            starting_step: 0,
            max: None,
            start_time: 0,
            step_width: 0,
            percent: 0.0,
            messages: HashMap::new(),
            overwrite: true,
            terminal: Terminal,
            previous_message: None,
            last_drawn_step: 0,
            last_drawn_max: None,
            max_source: MaxSource::Given,
            placeholders: HashMap::new(),
            osc: Arc::new(Mutex::new(Osc {
                output,
                max: None,
                percent: 0.0,
                state: None,
                written_percent: None,
            })),
        };
        bar.set_max_steps(Some(max));

        if 0.0 < min_seconds_between_redraws {
            bar.redraw_freq = None;
            bar.min_seconds_between_redraws = min_seconds_between_redraws;
        }

        if !decorated {
            // disable overwrite when output does not support ANSI codes.
            bar.overwrite = false;

            // set a reasonable redraw frequency so output isn't flooded
            bar.redraw_freq = None;
        }

        bar.start_time = clock::time();
        bar
    }

    /// The default `$minSecondsBetweenRedraws`.
    pub const DEFAULT_MIN_SECONDS_BETWEEN_REDRAWS: f64 = 1.0 / 25.0;

    /// Sets a placeholder formatter for a given name, globally for all
    /// instances of `ProgressBar` (`setPlaceholderFormatterDefinition()`).
    pub fn set_placeholder_formatter_definition(name: &str, callable: PlaceholderFormatter) {
        FORMATTERS.with(|formatters| {
            formatters
                .borrow_mut()
                .get_or_insert_with(init_placeholder_formatters)
                .insert(name.to_owned(), callable);
        });
    }

    /// `getPlaceholderFormatterDefinition($name)`.
    pub fn get_placeholder_formatter_definition(name: &str) -> Option<PlaceholderFormatter> {
        FORMATTERS.with(|formatters| {
            formatters
                .borrow_mut()
                .get_or_insert_with(init_placeholder_formatters)
                .get(name)
                .cloned()
        })
    }

    /// Sets a placeholder formatter for a given name, for this instance only.
    pub fn set_placeholder_formatter(&mut self, name: &str, callable: PlaceholderFormatter) {
        self.placeholders.insert(name.to_owned(), callable);
    }

    /// `getPlaceholderFormatter($name)`.
    pub fn get_placeholder_formatter(&self, name: &str) -> Option<PlaceholderFormatter> {
        self.placeholders
            .get(name)
            .cloned()
            .or_else(|| Self::get_placeholder_formatter_definition(name))
    }

    /// `setFormatDefinition($name, $format)`.
    pub fn set_format_definition(name: &str, format: &str) {
        FORMATS.with(|formats| {
            formats
                .borrow_mut()
                .get_or_insert_with(init_formats)
                .insert(name.to_owned(), format.to_owned());
        });
    }

    /// `getFormatDefinition($name)`.
    pub fn get_format_definition(name: &str) -> Option<String> {
        FORMATS.with(|formats| {
            formats
                .borrow_mut()
                .get_or_insert_with(init_formats)
                .get(name)
                .cloned()
        })
    }

    /// Associates a text with a named placeholder (`setMessage()`).
    pub fn set_message(&mut self, message: &str, name: &str) {
        self.messages.insert(name.to_owned(), message.to_owned());
    }

    /// `getMessage($name)`.
    pub fn get_message(&self, name: &str) -> Option<&str> {
        self.messages.get(name).map(String::as_str)
    }

    pub fn get_start_time(&self) -> i64 {
        self.start_time
    }

    pub fn get_max_steps(&self) -> i64 {
        self.max.unwrap_or(0)
    }

    pub fn get_progress(&self) -> i64 {
        self.step
    }

    fn get_step_width(&self) -> i64 {
        self.step_width
    }

    pub fn get_progress_percent(&self) -> f64 {
        self.percent
    }

    /// `getBarOffset()`.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "PHP's int and float arithmetic, as upstream"
    )]
    pub fn get_bar_offset(&self) -> f64 {
        if self.max.is_some() {
            return (self.percent * self.bar_width as f64).floor();
        }
        let position = if self.redraw_freq.is_none() {
            (5.0_f64.min(self.bar_width as f64 / 15.0) * self.write_count as f64) as i64
        } else {
            self.step
        };
        (position % self.bar_width) as f64
    }

    /// `getEstimated()`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int / int division gives a float"
    )]
    pub fn get_estimated(&self) -> f64 {
        if 0 == self.step || self.step == self.starting_step {
            return 0.0;
        }

        ((clock::time() - self.start_time) as f64 / (self.step - self.starting_step) as f64
            * self.max.unwrap_or(0) as f64)
            .round()
    }

    /// `getRemaining()`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int / int division gives a float"
    )]
    pub fn get_remaining(&self) -> f64 {
        if 0 == self.step || self.step == self.starting_step {
            return 0.0;
        }

        ((clock::time() - self.start_time) as f64 / (self.step - self.starting_step) as f64
            * (self.max.unwrap_or(0) - self.step) as f64)
            .round()
    }

    pub fn set_bar_width(&mut self, size: i64) {
        self.bar_width = size.max(1);
    }

    pub fn get_bar_width(&self) -> i64 {
        self.bar_width
    }

    pub fn set_bar_character(&mut self, char: &str) {
        self.bar_char = Some(char.to_owned());
    }

    pub fn get_bar_character(&self) -> &str {
        match &self.bar_char {
            Some(char) => char,
            None if self.max.is_some() => "=",
            None => &self.empty_bar_char,
        }
    }

    pub fn set_empty_bar_character(&mut self, char: &str) {
        char.clone_into(&mut self.empty_bar_char);
    }

    pub fn get_empty_bar_character(&self) -> &str {
        &self.empty_bar_char
    }

    pub fn set_progress_character(&mut self, char: &str) {
        char.clone_into(&mut self.progress_char);
    }

    pub fn get_progress_character(&self) -> &str {
        &self.progress_char
    }

    pub fn set_format(&mut self, format: &str) {
        self.format = None;
        self.internal_format = Some(format.to_owned());
    }

    /// Sets the redraw frequency, in steps (`setRedrawFrequency()`).
    pub fn set_redraw_frequency(&mut self, freq: Option<i64>) {
        self.redraw_freq = freq.map(|freq| freq.max(1));
    }

    pub fn min_seconds_between_redraws(&mut self, seconds: f64) {
        self.min_seconds_between_redraws = seconds;
    }

    pub fn max_seconds_between_redraws(&mut self, seconds: f64) {
        self.max_seconds_between_redraws = seconds;
    }

    /// Returns an iterator that will automatically update the progress bar
    /// when iterated (`iterate($iterable, $max)`). `$max` `None` is inferred
    /// from the iterator when its size is known (`is_countable()`), as for
    /// a PHP array; 0 means indeterminate. As PHP's generator, nothing is
    /// drawn before the first item is asked for.
    pub fn iterate<I: IntoIterator>(
        &mut self,
        iterable: I,
        max: Option<i64>,
    ) -> Iterate<&mut Self, I::IntoIter> {
        Iterate {
            bar: self,
            iter: iterable.into_iter(),
            max,
            state: IterateState::NotStarted,
        }
    }

    /// [`iterate`](Self::iterate) over a bar the iterator owns.
    pub fn into_iterate<I: IntoIterator>(
        self,
        iterable: I,
        max: Option<i64>,
    ) -> Iterate<Self, I::IntoIter> {
        Iterate {
            bar: self,
            iter: iterable.into_iter(),
            max,
            state: IterateState::NotStarted,
        }
    }

    /// Starts the progress output (`start($max, $startAt)`): `$max` `None`
    /// leaves it unchanged, 0 is indeterminate.
    pub fn start(&mut self, max: Option<i64>, start_at: i64) -> Result<()> {
        let start_at = start_at.max(0);
        self.start_time = clock::time();
        self.step = start_at;
        self.starting_step = start_at;

        if let Some(max) = max {
            self.set_max_steps(Some(max));
        } else if self.max_source == MaxSource::Inferred {
            // drop the max that a previous iterate() or finish() inferred
            self.set_max_steps(None);
        }

        if self.max.is_some_and(|max| max != 0 && start_at > max) {
            self.max = Some(start_at);
        }

        self.percent = if start_at == 0 { 0.0 } else { self.reached() };
        self.sync_osc();

        if self.output.with(|output| output.is_decorated()) {
            activate(&self.osc);
        }

        self.display()
    }

    /// Advances the progress output X steps (`advance($step)`).
    pub fn advance(&mut self, step: i64) -> Result<()> {
        self.set_progress(self.step + step)
    }

    /// Sets whether to overwrite the progressbar, false for new line.
    pub fn set_overwrite(&mut self, overwrite: bool) {
        self.overwrite = overwrite;
    }

    /// The part of the maximum that the step reached.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int / int division gives a float"
    )]
    fn reached(&self) -> f64 {
        match self.max {
            None => 0.0,
            Some(0) => 1.0,
            Some(max) => self.step as f64 / max as f64,
        }
    }

    /// `setProgress($step)`.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "PHP's int and float arithmetic, as upstream"
    )]
    pub fn set_progress(&mut self, mut step: i64) -> Result<()> {
        if self.max.is_some_and(|max| max != 0 && step > max) {
            self.max = Some(step);
        } else if step < 0 {
            step = 0;
        }

        let redraw_freq = self
            .redraw_freq
            .map_or_else(|| self.max.unwrap_or(10) as f64 / 10.0, |freq| freq as f64);
        let (prev_period, curr_period) = if 0.0 == redraw_freq {
            (0, 0)
        } else {
            (
                (self.step as f64 / redraw_freq) as i64,
                (step as f64 / redraw_freq) as i64,
            )
        };
        self.step = step;
        self.percent = self.reached();
        self.sync_osc();
        let time_interval = clock::microtime() - self.last_write_time;

        // Draw regardless of other limits
        if self.max == Some(step) {
            return self.display();
        }

        // Throttling
        if time_interval < self.min_seconds_between_redraws {
            return Ok(());
        }

        // Draw each step period, but not too late
        if prev_period != curr_period || time_interval >= self.max_seconds_between_redraws {
            self.display()?;
        }
        Ok(())
    }

    /// `setMaxSteps($max)`: `None` or 0 is indeterminate.
    pub fn set_max_steps(&mut self, max: Option<i64>) {
        let max = max.filter(|&max| 0 != max);

        self.format = None;
        self.max_source = MaxSource::Given;
        if let Some(max) = max {
            let max = max.max(0);
            self.max = Some(max);
            self.step_width = i64::try_from(Helper::width(&max.to_string())).unwrap_or(i64::MAX);
        } else {
            self.max = None;
            self.step_width = 4;
        }
        self.percent = self.reached().min(1.0);
        self.sync_osc();
    }

    /// Finishes the progress output (`finish()`).
    pub fn finish(&mut self) -> Result<()> {
        if self.max.is_some_and(|max| max != 0 && self.step > max) {
            // the max was lowered below the step with setMaxSteps(), raise it like setProgress() does
            self.max = Some(self.step);
        }

        let previous_max = self.max;

        let max = previous_max.unwrap_or(self.step);
        self.max = Some(max);
        if previous_max.is_none() {
            self.percent = 1.0;
            self.max_source = MaxSource::Inferred;
        }
        self.sync_osc();

        if self.step == max
            && !self.overwrite
            && self.last_drawn_step == self.step
            && [previous_max, self.max].contains(&self.last_drawn_max)
        {
            // prevent double output when the last frame already shows this step, against the max it had before finishing or this one
            // remember this max as drawn, so that calling finish() again does not draw the frame either
            self.last_drawn_max = self.max;
        } else {
            self.set_progress(max)?;
        }

        deactivate(&self.osc);
        write_osc_progress_reset(&self.osc)
    }

    /// Outputs the current progress string (`display()`).
    pub fn display(&mut self) -> Result<()> {
        if VERBOSITY_QUIET == self.output.with(|output| output.get_verbosity()) {
            return Ok(());
        }

        if self.format.is_none() {
            let format = self.internal_or_best_format();
            self.set_real_format(&format);
        }

        let line = self.build_line()?;
        self.overwrite(&line)?;
        self.last_drawn_step = self.step;
        self.last_drawn_max = self.max;
        write_osc_progress(&self.osc)
    }

    /// Removes the progress bar from the current line (`clear()`).
    ///
    /// This is useful if you wish to write some output
    /// while a progress bar is running.
    /// Call `display()` to show the progress bar again.
    pub fn clear(&mut self) -> Result<()> {
        if !self.overwrite {
            return Ok(());
        }

        if self.format.is_none() {
            let format = self.internal_or_best_format();
            self.set_real_format(&format);
        }

        self.overwrite("")?;
        deactivate(&self.osc);
        write_osc_progress_reset(&self.osc)
    }

    /// Pauses the OSC 9;4 taskbar progress indicator on all active
    /// progress bars (`pauseAll()`).
    ///
    /// Calls are reentrant; each call must be paired with a
    /// [`resume_all()`](Self::resume_all). Useful when prompting the user
    /// for input while a progress bar is running.
    pub fn pause_all() -> Result<()> {
        let paused = PAUSED_COUNT.get() + 1;
        PAUSED_COUNT.set(paused);
        if 1 != paused {
            return Ok(());
        }

        for bar in &active_instances() {
            write_osc_progress(bar)?;
        }
        Ok(())
    }

    /// Counterpart of [`pause_all()`](Self::pause_all) (`resumeAll()`).
    pub fn resume_all() -> Result<()> {
        let paused = PAUSED_COUNT.get() - 1;
        PAUSED_COUNT.set(paused);
        if 0 != paused {
            return Ok(());
        }

        for bar in &active_instances() {
            write_osc_progress(bar)?;
        }
        Ok(())
    }

    /// Copies `$this->max` and `$this->percent` where the other bars read
    /// them.
    fn sync_osc(&self) {
        let mut osc = lock(&self.osc);
        osc.max = self.max;
        osc.percent = self.percent;
    }

    /// `$this->internalFormat ?: $this->determineBestFormat()`.
    fn internal_or_best_format(&self) -> String {
        match &self.internal_format {
            Some(format) if !format.is_empty() && format != "0" => format.clone(),
            _ => self.determine_best_format().to_owned(),
        }
    }

    /// `setRealFormat($format)`.
    fn set_real_format(&mut self, format: &str) {
        // try to use the _nomax variant if available
        let nomax = if self.max.unwrap_or(0) == 0 {
            Self::get_format_definition(&format!("{format}_nomax"))
        } else {
            None
        };
        self.format = Some(
            nomax
                .or_else(|| Self::get_format_definition(format))
                .unwrap_or_else(|| format.to_owned()),
        );
    }

    /// Overwrites a previous message to the output (`overwrite()`).
    #[expect(
        clippy::cast_possible_wrap,
        reason = "line counts and widths are far below i64::MAX"
    )]
    fn overwrite(&mut self, message: &str) -> Result<()> {
        if self.previous_message.as_deref() == Some(message) {
            return Ok(());
        }

        let mut message = message.to_owned();
        let original_message = message.clone();

        if self.overwrite {
            if let Some(previous_message) = &self.previous_message {
                self.output.with(|output| -> Result<()> {
                    if output.as_section().is_some() {
                        let message_lines: Vec<&str> = previous_message.split('\n').collect();
                        let mut line_count = message_lines.len() as i64;

                        let last_line = message_lines.last().copied().unwrap_or("");
                        let last_line_without_decoration =
                            Helper::remove_decoration(output.get_formatter(), last_line)?;

                        // When the last previous line is empty (without formatting) it is already cleared by the section output, so we don't need to clear it again
                        if last_line_without_decoration.is_empty() {
                            line_count -= 1;
                        }

                        if let Some(section) = output.as_section() {
                            section.clear(Some(line_count));
                        }
                    } else {
                        let line_count = previous_message.matches('\n').count();
                        let mut cursor = Cursor::new(output, None);
                        for _ in 0..line_count {
                            cursor.move_to_column(1)?;
                            cursor.clear_line()?;
                            cursor.move_up(1)?;
                        }

                        cursor.move_to_column(1)?;
                        cursor.clear_line()?;
                    }
                    Ok(())
                })?;
            }
        } else if self.previous_message.is_some() {
            message = format!("\n{message}");
        }

        self.previous_message = Some(original_message);
        self.last_write_time = clock::microtime();

        self.output.with(|output| output.write(&message))?;
        self.write_count += 1;
        Ok(())
    }

    /// `determineBestFormat()`.
    fn determine_best_format(&self) -> &'static str {
        let has_max = self.max.unwrap_or(0) != 0;
        match self.output.with(|output| output.get_verbosity()) {
            // OutputInterface::VERBOSITY_QUIET: display is disabled anyway
            VERBOSITY_VERBOSE if has_max => FORMAT_VERBOSE,
            VERBOSITY_VERBOSE => FORMAT_VERBOSE_NOMAX,
            VERBOSITY_VERY_VERBOSE if has_max => FORMAT_VERY_VERBOSE,
            VERBOSITY_VERY_VERBOSE => FORMAT_VERY_VERBOSE_NOMAX,
            VERBOSITY_DEBUG if has_max => FORMAT_DEBUG,
            VERBOSITY_DEBUG => FORMAT_DEBUG_NOMAX,
            _ if has_max => FORMAT_NORMAL,
            _ => FORMAT_NORMAL_NOMAX,
        }
    }

    /// One `preg_replace_callback($regex, $callback, $this->format)` pass.
    fn replace_placeholders(&self, format: &str) -> Result<String> {
        let regex = placeholder_regex()?;

        let mut line = String::with_capacity(format.len());
        let mut last = 0;
        for captures in regex.captures_iter(format) {
            let captures = captures.map_err(|error| ConsoleError::Logic(error.to_string()))?;
            let (Some(whole), Some(name)) = (captures.get(0), captures.get(1)) else {
                continue;
            };
            line.push_str(&format[last..whole.start()]);
            last = whole.end();

            let text = if let Some(formatter) = self.get_placeholder_formatter(name.as_str()) {
                self.output.with(|output| formatter(self, output))?
            } else if let Some(message) = self.messages.get(name.as_str()) {
                message.clone()
            } else {
                line.push_str(whole.as_str());
                continue;
            };

            match captures.get(2) {
                Some(spec) => line.push_str(&sprintf_spec(spec.as_str(), &text)?),
                None => line.push_str(&text),
            }
        }
        line.push_str(&format[last..]);
        Ok(line)
    }

    /// `buildLine()`.
    #[expect(clippy::cast_possible_wrap, reason = "widths are far below i64::MAX")]
    fn build_line(&mut self) -> Result<String> {
        let format = self.format.clone().unwrap_or_default();
        let line = self.replace_placeholders(&format)?;

        // gets string length for each sub line with multiline format
        let lines_width = self.output.with(|output| -> Result<i64> {
            let mut width = 0;
            for sub_line in line.split('\n') {
                let sub_line = sub_line.trim_end_matches('\r');
                let length = Helper::width(&Helper::remove_decoration(
                    output.get_formatter(),
                    sub_line,
                )?);
                width = width.max(length as i64);
            }
            Ok(width)
        })?;

        let terminal_width = self.terminal.get_width();
        if lines_width <= terminal_width {
            return Ok(line);
        }

        self.set_bar_width(self.bar_width - lines_width + terminal_width);

        self.replace_placeholders(&format)
    }
}

/// `{%([a-z\-_]+)(?:\:([^%]+))?%}i`: a placeholder and its `sprintf()`
/// spec.
pub(super) fn placeholder_regex() -> Result<&'static Regex> {
    static REGEX: LazyLock<std::result::Result<Regex, fancy_regex::Error>> =
        LazyLock::new(|| Regex::new(r"(?i)%([a-z\-_]+)(?::([^%]+))?%"));
    REGEX
        .as_ref()
        .map_err(|error| ConsoleError::Logic(error.to_string()))
}

/// `sprintf('%'.$spec, $text)` for a placeholder's `:spec`: the `s`
/// conversion, with PHP's flags (`-`, `0`, space, `'c`), width and
/// precision, which count bytes as PHP does. Another conversion is
/// refused.
fn sprintf_spec(spec: &str, text: &str) -> Result<String> {
    let unsupported = || ConsoleError::Other {
        class: "ValueError".to_owned(),
        message: format!("Unsupported format in \"%{spec}\""),
    };
    let mut rest = spec;
    let mut left = false;
    let mut pad = ' ';
    loop {
        if let Some(after) = rest.strip_prefix('-') {
            left = true;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('0') {
            pad = '0';
            rest = after;
        } else if let Some(after) = rest.strip_prefix(' ') {
            pad = ' ';
            rest = after;
        } else if let Some(after) = rest.strip_prefix('\'') {
            let mut chars = after.chars();
            pad = chars.next().ok_or_else(unsupported)?;
            rest = chars.as_str();
        } else {
            break;
        }
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let width: i64 = if digits == 0 {
        0
    } else {
        rest[..digits].parse().map_err(|_| unsupported())?
    };
    rest = &rest[digits..];
    let mut text = text.to_owned();
    if let Some(after) = rest.strip_prefix('.') {
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let precision: usize = if digits == 0 {
            0
        } else {
            after[..digits].parse().map_err(|_| unsupported())?
        };
        if precision < text.len() {
            let bytes = text.as_bytes()[..precision].to_vec();
            text = String::from_utf8(bytes)
                .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        }
        rest = &after[digits..];
    }
    if rest != "s" {
        return Err(unsupported());
    }
    let pad_type = if left { PadType::Right } else { PadType::Left };
    // PHP pads a left-justified value with spaces only when the pad is 0.
    let pad = if left && pad == '0' { ' ' } else { pad };
    Ok(str_pad(&text, width, &pad.to_string(), pad_type))
}

/// `initPlaceholderFormatters()`.
#[expect(
    clippy::too_many_lines,
    reason = "one closure per placeholder, as upstream"
)]
fn init_placeholder_formatters() -> HashMap<String, PlaceholderFormatter> {
    let mut formatters: HashMap<String, PlaceholderFormatter> = HashMap::new();
    formatters.insert(
        "bar".to_owned(),
        Arc::new(|bar: &ProgressBar, output: &mut dyn OutputInterface| {
            let complete_bars = bar.get_bar_offset();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "str_repeat() of a floored float"
            )]
            let mut display = bar
                .get_bar_character()
                .repeat(complete_bars.max(0.0) as usize);
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP compares the float with the int"
            )]
            if complete_bars < bar.get_bar_width() as f64 {
                let progress_length = Helper::length(&Helper::remove_decoration(
                    output.get_formatter(),
                    bar.get_progress_character(),
                )?);
                #[expect(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "PHP's int and float arithmetic, as upstream"
                )]
                let empty_bars =
                    (bar.get_bar_width() as f64 - complete_bars - progress_length as f64).max(0.0)
                        as usize;
                display.push_str(bar.get_progress_character());
                display.push_str(&bar.get_empty_bar_character().repeat(empty_bars));
            }

            Ok(display)
        }),
    );
    formatters.insert(
        "elapsed".to_owned(),
        Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
            #[expect(clippy::cast_precision_loss, reason = "seconds as PHP's int|float")]
            let elapsed = (clock::time() - bar.get_start_time()) as f64;
            Ok(Helper::format_time(elapsed, 2))
        }),
    );
    formatters.insert(
        "remaining".to_owned(),
        Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
            if bar.max.is_none() {
                return Err(ConsoleError::Logic(
                    "Unable to display the remaining time if the maximum number of steps is not set."
                        .to_owned(),
                ));
            }

            Ok(Helper::format_time(bar.get_remaining(), 2))
        }),
    );
    formatters.insert(
        "estimated".to_owned(),
        Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
            if bar.max.is_none() {
                return Err(ConsoleError::Logic(
                    "Unable to display the estimated time if the maximum number of steps is not set."
                        .to_owned(),
                ));
            }

            Ok(Helper::format_time(bar.get_estimated(), 2))
        }),
    );
    formatters.insert(
        "memory".to_owned(),
        Arc::new(|_: &ProgressBar, _: &mut dyn OutputInterface| {
            Ok(Helper::format_memory(memory_get_usage()))
        }),
    );
    formatters.insert(
        "current".to_owned(),
        Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
            Ok(str_pad(
                &bar.get_progress().to_string(),
                bar.get_step_width(),
                " ",
                PadType::Left,
            ))
        }),
    );
    formatters.insert(
        "max".to_owned(),
        Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
            Ok(bar.get_max_steps().to_string())
        }),
    );
    formatters.insert(
        "percent".to_owned(),
        Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
            Ok(float_to_string(
                (bar.get_progress_percent() * 100.0).floor(),
            ))
        }),
    );
    formatters
}

/// `initFormats()`.
fn init_formats() -> HashMap<String, String> {
    [
        (FORMAT_NORMAL, " %current%/%max% [%bar%] %percent:3s%%"),
        (FORMAT_NORMAL_NOMAX, " %current% [%bar%]"),
        (
            FORMAT_VERBOSE,
            " %current%/%max% [%bar%] %percent:3s%% %elapsed:6s%",
        ),
        (FORMAT_VERBOSE_NOMAX, " %current% [%bar%] %elapsed:6s%"),
        (
            FORMAT_VERY_VERBOSE,
            " %current%/%max% [%bar%] %percent:3s%% %elapsed:6s%/%estimated:-6s%",
        ),
        (FORMAT_VERY_VERBOSE_NOMAX, " %current% [%bar%] %elapsed:6s%"),
        (
            FORMAT_DEBUG,
            " %current%/%max% [%bar%] %percent:3s%% %elapsed:6s%/%estimated:-6s% %memory:6s%",
        ),
        (
            FORMAT_DEBUG_NOMAX,
            " %current% [%bar%] %elapsed:6s% %memory:6s%",
        ),
    ]
    .into_iter()
    .map(|(name, format)| (name.to_owned(), format.to_owned()))
    .collect()
}

enum IterateState {
    NotStarted,
    /// Started; whether an item was given (and the bar advances before the
    /// next one).
    Running {
        yielded: bool,
    },
    Done,
}

/// The generator `iterate()` returns, over the bar `B` (borrowed, or
/// owned as by [`ProgressBar::into_iterate`]).
pub struct Iterate<B, I> {
    bar: B,
    iter: I,
    max: Option<i64>,
    state: IterateState,
}

impl<B: BorrowMut<ProgressBar>, I: Iterator> Iterate<B, I> {
    fn step(&mut self) -> Result<Option<I::Item>> {
        let bar = self.bar.borrow_mut();
        match self.state {
            IterateState::Done => return Ok(None),
            IterateState::NotStarted => {
                let mut source = MaxSource::Given;
                let mut max = self.max.filter(|&max| 0 != max);
                if max.is_none() {
                    // is_countable($iterable) ? count($iterable) : null
                    let (lower, upper) = self.iter.size_hint();
                    if Some(lower) == upper {
                        max = Some(i64::try_from(lower).unwrap_or(i64::MAX));
                        source = MaxSource::Inferred;
                    }
                }

                if Some(0) == max {
                    self.state = IterateState::Done;
                    bar.max = Some(0);
                    bar.step_width = 2;
                    bar.max_source = MaxSource::Inferred;
                    bar.sync_osc();
                    bar.finish()?;
                    return Ok(None);
                }

                bar.start(max, 0)?;
                bar.max_source = source;
                self.state = IterateState::Running { yielded: false };
            }
            IterateState::Running { yielded: true } => {
                bar.advance(1)?;
            }
            IterateState::Running { yielded: false } => {}
        }

        if let Some(item) = self.iter.next() {
            self.state = IterateState::Running { yielded: true };
            return Ok(Some(item));
        }

        self.state = IterateState::Done;
        bar.finish()?;
        Ok(None)
    }
}

impl<B: BorrowMut<ProgressBar>, I: Iterator> Iterator for Iterate<B, I> {
    type Item = Result<I::Item>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.step() {
            Ok(item) => item.map(Ok),
            Err(error) => {
                self.state = IterateState::Done;
                Some(Err(error))
            }
        }
    }
}
