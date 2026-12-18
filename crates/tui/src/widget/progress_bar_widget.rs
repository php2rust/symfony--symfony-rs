//! `Symfony\Component\Tui\Widget\ProgressBarWidget`: an animated progress
//! bar, determinate (with max steps) or indeterminate (no max), drawn from
//! a format string with placeholders.
//!
//! Built-in placeholders: `%current%`, `%max%`, `%bar%`, `%percent%`,
//! `%elapsed%`, `%remaining%`, `%estimated%`, `%memory%`, `%message%`.
//!
//! `memory_get_usage(true)` has no Rust equivalent: `%memory%` reports
//! 0 B, as the console port's progress bar does.
//!
//! Upstream: symfony/tui Widget/ProgressBarWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use indexmap::IndexMap;

use super::util::string_utils;
use super::{AbstractWidget, Lines, ScheduledTickTrait, Widget, WidgetContext, downcast};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::php::{int_floor, php_int};
use crate::render::RenderContext;

const TICK_INTERVAL_MS: i64 = 100;

/// A placeholder formatter: `\Closure(self): string`.
pub type PlaceholderFormatter = Rc<dyn Fn(&ProgressBarWidget) -> Vec<u8>>;

thread_local! {
    /// `ProgressBarWidget::$defaultPlaceholderFormatters`, for every
    /// instance.
    static DEFAULT_PLACEHOLDER_FORMATTERS: RefCell<IndexMap<String, PlaceholderFormatter>> =
        RefCell::new(IndexMap::new());
}

/// `ProgressBarWidget`.
pub struct ProgressBarWidget {
    base: AbstractWidget,
    scheduled_tick: ScheduledTickTrait,
    step: Cell<i64>,
    starting_step: Cell<i64>,
    max: Cell<Option<i64>>,
    step_width: Cell<i64>,
    percent: Cell<f64>,
    start_time: Cell<i64>,
    running: Cell<bool>,
    bar_width: Cell<i64>,
    bar_char: RefCell<Vec<u8>>,
    empty_bar_char: RefCell<Vec<u8>>,
    progress_char: RefCell<Vec<u8>>,
    format: RefCell<Vec<u8>>,
    messages: RefCell<IndexMap<String, Vec<u8>>>,
    placeholder_formatters: RefCell<IndexMap<String, PlaceholderFormatter>>,
}

/// `\strlen((string) $n)`.
fn int_len(n: i64) -> i64 {
    i64::try_from(n.to_string().len()).unwrap_or(i64::MAX)
}

/// A count of columns, as a length.
fn columns(n: i64) -> usize {
    usize::try_from(n.max(0)).unwrap_or(0)
}

/// `time()`.
fn time() -> i64 {
    php_value::clock::time()
}

impl ProgressBarWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\ProgressBarWidget";

    /// Normal format: ` 3/10 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━]  30%`.
    pub const FORMAT_NORMAL: &'static str = " %current%/%max% [%bar%] %percent:3s%%";

    /// Indeterminate format (no max): ` 42 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━]`.
    pub const FORMAT_INDETERMINATE: &'static str = " %current% [%bar%]";

    /// Verbose format: ` 3/10 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━]  30% 0:05`.
    pub const FORMAT_VERBOSE: &'static str = " %current%/%max% [%bar%] %percent:3s%% %elapsed:6s%";

    /// Very verbose format: ` 3/10 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━]  30% 0:05/0:15`.
    pub const FORMAT_VERY_VERBOSE: &'static str =
        " %current%/%max% [%bar%] %percent:3s%% %elapsed:6s%/%estimated:-6s%";

    /// Debug format with memory: ` 3/10 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━]  30% 0:05/0:15 12.0 MiB`.
    pub const FORMAT_DEBUG: &'static str =
        " %current%/%max% [%bar%] %percent:3s%% %elapsed:6s%/%estimated:-6s% %memory:6s%";

    /// Verbose indeterminate format: ` 42 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━] 0:05`.
    pub const FORMAT_VERBOSE_INDETERMINATE: &'static str = " %current% [%bar%] %elapsed:6s%";

    /// Debug indeterminate format: ` 42 [━━━━━━━━━━━━━━━━━━━━━━━━━━━━] 0:05 12.0 MiB`.
    pub const FORMAT_DEBUG_INDETERMINATE: &'static str =
        " %current% [%bar%] %elapsed:6s% %memory:6s%";

    /// `new ProgressBarWidget($max)`: the default format for the mode.
    #[must_use]
    pub fn new(max: i64) -> Rc<Self> {
        Self::with(max, None::<Vec<u8>>)
    }

    /// `new ProgressBarWidget($max, $format)`.
    #[must_use]
    pub fn with(max: i64, format: Option<impl Into<Vec<u8>>>) -> Rc<Self> {
        let widget = Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            scheduled_tick: ScheduledTickTrait::default(),
            step: Cell::new(0),
            starting_step: Cell::new(0),
            max: Cell::new(None),
            step_width: Cell::new(4),
            percent: Cell::new(0.0),
            start_time: Cell::new(time()),
            running: Cell::new(false),
            bar_width: Cell::new(28),
            bar_char: RefCell::new("━".as_bytes().to_vec()),
            empty_bar_char: RefCell::new("━".as_bytes().to_vec()),
            progress_char: RefCell::new(Vec::new()),
            format: RefCell::new(format.map_or_else(
                || {
                    if max > 0 {
                        Self::FORMAT_NORMAL
                    } else {
                        Self::FORMAT_INDETERMINATE
                    }
                    .as_bytes()
                    .to_vec()
                },
                Into::into,
            )),
            messages: RefCell::new(IndexMap::new()),
            placeholder_formatters: RefCell::new(IndexMap::new()),
        };
        widget.set_max_steps(max);

        AbstractWidget::share(widget)
    }

    /// `start()`: start (or restart) the progress bar; a `max` of 0 makes
    /// it indeterminate, `None` keeps the current one.
    pub fn start(&self, max: Option<i64>, start_at: i64) {
        let start_at = start_at.max(0);
        self.start_time.set(time());
        self.step.set(start_at);
        self.starting_step.set(start_at);
        self.percent.set(0.0);
        self.running.set(true);

        if let Some(max) = max {
            self.set_max_steps(max);
        }

        if start_at > 0 {
            self.set_progress(start_at);
        }

        self.base.invalidate();
        self.request_render();
        #[expect(
            clippy::cast_precision_loss,
            reason = "TICK_INTERVAL_MS / 1000, as PHP's int division to float"
        )]
        let interval = TICK_INTERVAL_MS as f64 / 1000.0;
        // A positive interval is always accepted.
        drop(self.scheduled_tick.start_scheduled_tick(
            interval,
            self.base.get_context().as_ref(),
            self.tick_callback(),
        ));
    }

    /// `advance()`: by a number of steps.
    pub fn advance(&self, step: i64) {
        self.set_progress(self.step.get().saturating_add(step));
    }

    /// `setProgress()`: a step beyond the max extends it.
    pub fn set_progress(&self, step: i64) {
        let mut step = step;
        if let Some(max) = self.max.get()
            && step > max
        {
            self.max.set(Some(step));
            self.step_width.set(int_len(step));
        } else if step < 0 {
            step = 0;
        }

        self.step.set(step);

        #[expect(clippy::cast_precision_loss, reason = "PHP's (float) cast")]
        self.percent.set(match self.max.get() {
            None => 0.0,
            Some(0) => 1.0,
            Some(max) => step as f64 / max as f64,
        });

        self.base.invalidate();
        self.request_render();
    }

    /// `finish()`: jump to the max.
    pub fn finish(&self) {
        let max = if let Some(max) = self.max.get() {
            max
        } else {
            let max = self.step.get();
            self.max.set(Some(max));
            self.step_width.set(int_len(max));
            max
        };

        self.set_progress(max);
        self.running.set(false);
        self.scheduled_tick
            .clear_scheduled_tick(self.base.get_context().as_ref());
    }

    /// `isRunning()`.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running.get()
    }

    /// `getProgress()`: the current step.
    #[must_use]
    pub fn get_progress(&self) -> i64 {
        self.step.get()
    }

    /// `getMaxSteps()`: 0 if indeterminate.
    #[must_use]
    pub fn get_max_steps(&self) -> i64 {
        self.max.get().unwrap_or(0)
    }

    /// `getProgressPercent()`: 0.0 to 1.0.
    #[must_use]
    pub fn get_progress_percent(&self) -> f64 {
        self.percent.get()
    }

    /// `getStartTime()`: a Unix timestamp.
    #[must_use]
    pub fn get_start_time(&self) -> i64 {
        self.start_time.get()
    }

    /// `getEstimated()`: the estimated total time in seconds.
    #[must_use]
    pub fn get_estimated(&self) -> f64 {
        let step = self.step.get();
        if step == 0 || step == self.starting_step.get() {
            return 0.0;
        }

        (self.per_step() * Self::float(self.max.get().unwrap_or(step))).round()
    }

    /// `getRemaining()`: the estimated remaining time in seconds.
    #[must_use]
    pub fn get_remaining(&self) -> f64 {
        let step = self.step.get();
        let Some(max) = self.max.get() else {
            return 0.0;
        };
        if step == 0 || step == self.starting_step.get() {
            return 0.0;
        }

        (self.per_step() * Self::float(max - step)).round()
    }

    /// `(time() - $this->startTime) / ($this->step - $this->startingStep)`.
    fn per_step(&self) -> f64 {
        Self::float(time() - self.start_time.get())
            / Self::float(self.step.get() - self.starting_step.get())
    }

    #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
    const fn float(n: i64) -> f64 {
        n as f64
    }

    /// `getBarOffset()`: the number of filled characters.
    #[must_use]
    pub fn get_bar_offset(&self) -> i64 {
        if self.max.get().is_some() {
            return int_floor(self.percent.get() * Self::float(self.bar_width.get()));
        }

        self.step.get() % self.bar_width.get()
    }

    /// `getStepWidth()`: the width reserved for the step number.
    #[must_use]
    pub fn get_step_width(&self) -> i64 {
        self.step_width.get()
    }

    /// `setFormat()`.
    pub fn set_format(&self, format: impl Into<Vec<u8>>) -> &Self {
        self.format.replace(format.into());
        self.base.invalidate();
        self
    }

    /// `getFormat()`.
    #[must_use]
    pub fn get_format(&self) -> Vec<u8> {
        self.format.borrow().clone()
    }

    /// `setBarWidth()`: at least 1.
    pub fn set_bar_width(&self, width: i64) -> &Self {
        self.bar_width.set(width.max(1));
        self.base.invalidate();
        self
    }

    /// `getBarWidth()`: in characters.
    #[must_use]
    pub fn get_bar_width(&self) -> i64 {
        self.bar_width.get()
    }

    /// `setBarCharacter()`: for the filled part of the bar.
    pub fn set_bar_character(&self, char: impl Into<Vec<u8>>) -> &Self {
        self.bar_char.replace(char.into());
        self.base.invalidate();
        self
    }

    /// `getBarCharacter()`.
    #[must_use]
    pub fn get_bar_character(&self) -> Vec<u8> {
        self.bar_char.borrow().clone()
    }

    /// `setEmptyBarCharacter()`: for the empty part of the bar.
    pub fn set_empty_bar_character(&self, char: impl Into<Vec<u8>>) -> &Self {
        self.empty_bar_char.replace(char.into());
        self.base.invalidate();
        self
    }

    /// `getEmptyBarCharacter()`.
    #[must_use]
    pub fn get_empty_bar_character(&self) -> Vec<u8> {
        self.empty_bar_char.borrow().clone()
    }

    /// `setProgressCharacter()`: displayed at the progress position.
    pub fn set_progress_character(&self, char: impl Into<Vec<u8>>) -> &Self {
        self.progress_char.replace(char.into());
        self.base.invalidate();
        self
    }

    /// `getProgressCharacter()`.
    #[must_use]
    pub fn get_progress_character(&self) -> Vec<u8> {
        self.progress_char.borrow().clone()
    }

    /// `setMaxSteps()`: 0 or less makes the bar indeterminate.
    pub fn set_max_steps(&self, max: i64) {
        if max <= 0 {
            self.max.set(None);
            self.step_width.set(4);
        } else {
            self.max.set(Some(max));
            self.step_width.set(int_len(max));
        }

        self.percent.set(match self.max.get() {
            Some(max) => crate::php::min(1.0, Self::float(self.step.get()) / Self::float(max)),
            None => 0.0,
        });
        self.base.invalidate();
    }

    /// `setMessage($message, $name)`: a named message for the format
    /// string's `%name%`; upstream's default name is `message`.
    pub fn set_message(&self, message: impl AsRef<[u8]>, name: &str) -> &Self {
        let message = string_utils::strip_control_bytes(&to_single_line(
            &string_utils::sanitize_utf8(message.as_ref()),
        ));
        self.messages.borrow_mut().insert(name.to_owned(), message);
        self.base.invalidate();
        self.request_render();
        self
    }

    /// `getMessage($name)`.
    #[must_use]
    pub fn get_message(&self, name: &str) -> Option<Vec<u8>> {
        self.messages.borrow().get(name).cloned()
    }

    /// `setPlaceholderFormatter()`: for this instance.
    pub fn set_placeholder_formatter(
        &self,
        name: &str,
        formatter: impl Fn(&Self) -> Vec<u8> + 'static,
    ) -> &Self {
        self.placeholder_formatters
            .borrow_mut()
            .insert(name.to_owned(), Rc::new(formatter));
        self.base.invalidate();
        self
    }

    /// `getPlaceholderFormatter()`: the instance's, then the global one.
    #[must_use]
    pub fn get_placeholder_formatter(&self, name: &str) -> Option<PlaceholderFormatter> {
        if let Some(formatter) = self.placeholder_formatters.borrow().get(name) {
            return Some(Rc::clone(formatter));
        }

        DEFAULT_PLACEHOLDER_FORMATTERS.with_borrow(|formatters| formatters.get(name).cloned())
    }

    /// `ProgressBarWidget::setDefaultPlaceholderFormatter()`: for every
    /// instance (thread-local, standing for PHP's static).
    pub fn set_default_placeholder_formatter(
        name: &str,
        formatter: impl Fn(&Self) -> Vec<u8> + 'static,
    ) {
        DEFAULT_PLACEHOLDER_FORMATTERS.with_borrow_mut(|formatters| {
            formatters.insert(name.to_owned(), Rc::new(formatter));
        });
    }

    /// `tick()`: in indeterminate mode, advance the bar offset by one
    /// cell; in determinate mode only invalidate, so the time and memory
    /// placeholders refresh. Whether the bar runs.
    pub fn tick(&self) -> bool {
        if !self.running.get() {
            return false;
        }

        if self.max.get().is_none() {
            self.step.set(self.step.get().saturating_add(1));
        }

        self.base.invalidate();
        true
    }

    /// The scheduled tick. Rust only: upstream's tests read the private
    /// trait state by reflection.
    #[must_use]
    pub const fn scheduled_tick(&self) -> &ScheduledTickTrait {
        &self.scheduled_tick
    }

    fn this(&self) -> &dyn Widget {
        self
    }

    /// `$this->getContext()?->requestRender()`.
    fn request_render(&self) {
        if let Some(context) = self.base.get_context() {
            context.request_render(false);
        }
    }

    /// `onScheduledTick()`: `$this->tick()`, through a weak reference.
    fn tick_callback(&self) -> impl FnMut() + 'static {
        let this: Weak<dyn Widget> = self.base.this().map_or_else(
            || Weak::<Self>::new() as Weak<dyn Widget>,
            |this| Rc::downgrade(&this),
        );
        move || {
            if let Some(widget) = this.upgrade()
                && let Some(bar) = downcast::<Self>(&widget)
            {
                bar.tick();
            }
        }
    }

    /// `buildLine()`.
    fn build_line(&self, available_width: i64) -> Vec<u8> {
        let format = self.format.borrow().clone();

        // First pass: resolve all placeholders to measure total width
        let mut line = self.replace_placeholders(&format);

        // If the line is too wide, shrink the bar to fit
        let line_width = width(&line);
        if line_width <= available_width {
            return line;
        }

        // Shrink as far as the bar goes, down to a single cell. Giving up
        // when the overflow is larger than the bar would leave the line at
        // its full width, so a terminal narrow enough to swallow the whole
        // bar produced a wider line than a slightly wider one did.
        let bar_width = self.bar_width.get();
        let new_bar_width = (bar_width - (line_width - available_width)).max(1);
        if new_bar_width != bar_width {
            self.bar_width.set(new_bar_width);
            line = self.replace_placeholders(&format);
            self.bar_width.set(bar_width);
        }

        // The rest of the format (counters, percentage, message) can still
        // outgrow the available columns on its own; the Renderer rejects an
        // over-wide line, so cut it instead of aborting the render.
        AnsiUtils::truncate_to_width(&line, available_width, b"", false)
    }

    /// `replacePlaceholders()`: `{%([a-z\-_]+)(?::([^%]+))?%}i`, each
    /// match replaced by its text, an unknown placeholder kept.
    fn replace_placeholders(&self, format: &[u8]) -> Vec<u8> {
        let mut result = Vec::with_capacity(format.len());
        let mut at = 0;
        while at < format.len() {
            if format[at] == b'%'
                && let Some((name, spec, end)) = match_placeholder(format, at)
            {
                match self.placeholder_text(name) {
                    Some(text) => match spec {
                        Some(spec) => result.extend(sprintf_spec(spec, &text)),
                        None => result.extend(text),
                    },
                    None => result.extend_from_slice(&format[at..end]),
                }
                at = end;
            } else {
                result.push(format[at]);
                at += 1;
            }
        }
        result
    }

    /// The text of a placeholder, `None` for an unknown one.
    fn placeholder_text(&self, name: &[u8]) -> Option<Vec<u8>> {
        let text = match name {
            b"bar" => self.render_bar(),
            b"elapsed" => format_time(time() - self.start_time.get()).into_bytes(),
            b"remaining" => format_time(float_to_int(self.get_remaining())).into_bytes(),
            b"estimated" => format_time(float_to_int(self.get_estimated())).into_bytes(),
            b"memory" => format_memory(memory_get_usage()).into_bytes(),
            b"current" => format!(
                "{:>width$}",
                self.step.get(),
                width = columns(self.step_width.get())
            )
            .into_bytes(),
            b"max" => self.get_max_steps().to_string().into_bytes(),
            b"percent" => int_floor(self.percent.get() * 100.0)
                .to_string()
                .into_bytes(),
            _ => {
                let name = String::from_utf8_lossy(name);
                if let Some(formatter) = self.get_placeholder_formatter(&name) {
                    formatter(self)
                } else {
                    return self.messages.borrow().get(&*name).cloned();
                }
            }
        };

        Some(text)
    }

    /// `renderBar()`: the bar width is a number of columns, so how many
    /// times a character goes into it depends on how wide that character
    /// draws.
    fn render_bar(&self) -> Vec<u8> {
        let bar_width = self.bar_width.get();
        let complete_columns = self.get_bar_offset();
        let styled_complete = self.this().apply_element(
            "bar-fill",
            &repeat_to_width(&self.bar_char.borrow(), complete_columns),
        );

        if complete_columns < bar_width {
            let mut remaining_columns = bar_width - complete_columns;

            let mut styled_progress = Vec::new();
            let progress_char = self.progress_char.borrow().clone();
            let progress_columns = width(&progress_char);
            if !progress_char.is_empty() && progress_columns <= remaining_columns {
                styled_progress = self.this().apply_element("bar-progress", &progress_char);
                remaining_columns -= progress_columns;
            }

            let styled_empty = self.this().apply_element(
                "bar-empty",
                &repeat_to_width(&self.empty_bar_char.borrow(), remaining_columns),
            );

            return [styled_complete, styled_progress, styled_empty].concat();
        }

        styled_complete
    }
}

impl Widget for ProgressBarWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns_available = context.get_columns();
        let line = self.build_line(columns_available);

        let styled_line = self.this().apply_element("text", &line);
        let visible_len = width(&styled_line);
        let right_fill = vec![b' '; columns(columns_available - visible_len)];

        Ok(vec![[styled_line, right_fill].concat()])
    }

    fn on_attach(&self, _context: &Rc<WidgetContext>) {
        if self.running.get() {
            // The interval was valid when it was started.
            drop(
                self.scheduled_tick
                    .resume_scheduled_tick(self.base.get_context().as_ref(), self.tick_callback()),
            );
        }
    }

    fn on_detach(&self) {
        self.scheduled_tick
            .stop_scheduled_tick(self.base.get_context().as_ref());
    }
}

/// The visible width of bytes, as an int.
fn width(bytes: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(bytes)).unwrap_or(i64::MAX)
}

/// `(int)` of a rounded float.
fn float_to_int(value: f64) -> i64 {
    php_value::numeric::float_to_int(value)
}

/// `memory_get_usage(true)`: Rust has no such figure.
const fn memory_get_usage() -> i64 {
    0
}

/// A placeholder's name, its `sprintf()` spec and the offset after it.
type Placeholder<'a> = (&'a [u8], Option<&'a [u8]>, usize);

/// The placeholder at `at` (a `%`), if one starts there.
fn match_placeholder(format: &[u8], at: usize) -> Option<Placeholder<'_>> {
    let name_start = at + 1;
    let name_len = format[name_start..]
        .iter()
        .take_while(|&&b| b.is_ascii_alphabetic() || b == b'-' || b == b'_')
        .count();
    if name_len == 0 {
        return None;
    }
    let name_end = name_start + name_len;
    let name = &format[name_start..name_end];

    match format.get(name_end) {
        Some(b'%') => Some((name, None, name_end + 1)),
        Some(b':') => {
            let spec_start = name_end + 1;
            let spec_len = format[spec_start..]
                .iter()
                .take_while(|&&b| b != b'%')
                .count();
            let spec_end = spec_start + spec_len;
            if spec_len == 0 || spec_end >= format.len() {
                return None;
            }
            Some((name, Some(&format[spec_start..spec_end]), spec_end + 1))
        }
        _ => None,
    }
}

/// `sprintf('%'.$spec, $text)`: PHP's flags (`-`, `+`, `0`, space, `'c`),
/// width and precision, counted in bytes as PHP does, for the `s`
/// conversion and the `d` one; any other conversion leaves the text as is.
fn sprintf_spec(spec: &[u8], text: &[u8]) -> Vec<u8> {
    let mut rest = spec;
    let mut left = false;
    let mut plus = false;
    let mut pad = b' ';
    loop {
        match rest {
            [b'-', after @ ..] => {
                left = true;
                rest = after;
            }
            [b'+', after @ ..] => {
                plus = true;
                rest = after;
            }
            [b'0', after @ ..] => {
                pad = b'0';
                rest = after;
            }
            [b' ', after @ ..] => {
                pad = b' ';
                rest = after;
            }
            [b'\'', c, after @ ..] => {
                pad = *c;
                rest = after;
            }
            _ => break,
        }
    }
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let width = usize::try_from(php_int(&rest[..digits])).unwrap_or(0);
    rest = &rest[digits..];
    let mut precision = None;
    if let [b'.', after @ ..] = rest {
        let digits = after.iter().take_while(|b| b.is_ascii_digit()).count();
        precision = Some(usize::try_from(php_int(&after[..digits])).unwrap_or(0));
        rest = &after[digits..];
    }

    let (sign, mut body) = match rest {
        [b's'] => {
            let mut body = text.to_vec();
            if let Some(precision) = precision {
                body.truncate(precision);
            }
            (Vec::new(), body)
        }
        [b'd'] => {
            let n = php_int(text);
            let sign: &[u8] = if n < 0 {
                b"-"
            } else if plus {
                b"+"
            } else {
                b""
            };
            (sign.to_vec(), n.unsigned_abs().to_string().into_bytes())
        }
        _ => return text.to_vec(),
    };

    let fill = width.saturating_sub(sign.len() + body.len());
    if left {
        let mut out = sign;
        out.append(&mut body);
        out.extend(std::iter::repeat_n(pad, fill));
        out
    } else if pad == b'0' {
        let mut out = sign;
        out.extend(std::iter::repeat_n(pad, fill));
        out.append(&mut body);
        out
    } else {
        let mut out: Vec<u8> = std::iter::repeat_n(pad, fill).collect();
        out.extend(sign);
        out.append(&mut body);
        out
    }
}

/// `repeatToWidth()`: a character repeated to fill exactly the columns,
/// padded with spaces when it does not divide evenly.
fn repeat_to_width(char: &[u8], column_count: i64) -> Vec<u8> {
    if column_count <= 0 {
        return Vec::new();
    }

    let char_columns = width(char);
    if char_columns < 1 {
        return vec![b' '; columns(column_count)];
    }

    let count = column_count / char_columns;

    [
        char.repeat(columns(count)),
        vec![b' '; columns(column_count - count * char_columns)],
    ]
    .concat()
}

/// `formatTime()`.
fn format_time(secs: i64) -> String {
    let secs = secs.max(0);
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;

    if hours > 0 {
        return format!("{hours}:{minutes:02}:{seconds:02}");
    }

    format!("{minutes}:{seconds:02}")
}

/// `formatMemory()`.
#[expect(clippy::cast_precision_loss, reason = "PHP's int to float division")]
fn format_memory(memory: i64) -> String {
    if memory >= 1024 * 1024 * 1024 {
        return format!("{:.1} GiB", memory as f64 / 1024.0 / 1024.0 / 1024.0);
    }

    if memory >= 1024 * 1024 {
        return format!("{:.1} MiB", memory as f64 / 1024.0 / 1024.0);
    }

    if memory >= 1024 {
        return format!("{} KiB", memory / 1024);
    }

    format!("{memory} B")
}

/// `toSingleLine()`: `preg_replace('/[\r\n]+/', ' ', $text)`.
fn to_single_line(text: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(text.len());
    let mut in_break = false;
    for &b in text {
        if b == b'\r' || b == b'\n' {
            if !in_break {
                result.push(b' ');
                in_break = true;
            }
        } else {
            result.push(b);
            in_break = false;
        }
    }
    result
}
