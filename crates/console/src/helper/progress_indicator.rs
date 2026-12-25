//! Port of Symfony\Component\Console\Helper\ProgressIndicator.php: an
//! animated indicator for a task of unknown length.
//!
//! As [`ProgressBar`](super::progress_bar::ProgressBar), the indicator
//! writes to a [`SharedOutput`], `self::$formatters` is kept per thread,
//! the clock is php-value's (mocked by `time-sensitive` tests) and
//! `memory_get_usage(true)` reports 0.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/ProgressIndicator.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::clock;

use super::helper::Helper;
use super::progress_bar::{memory_get_usage, placeholder_regex};
use crate::exception::{ConsoleError, Result};
use crate::output::output::{
    VERBOSITY_DEBUG, VERBOSITY_QUIET, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use crate::output::shared_output::SharedOutput;

/// `FORMATS`.
const FORMATS: [(&str, &str); 6] = [
    ("normal", " %indicator% %message%"),
    ("normal_no_ansi", " %message%"),
    ("verbose", " %indicator% %message% (%elapsed:6s%)"),
    ("verbose_no_ansi", " %message% (%elapsed:6s%)"),
    (
        "very_verbose",
        " %indicator% %message% (%elapsed:6s%, %memory:6s%)",
    ),
    (
        "very_verbose_no_ansi",
        " %message% (%elapsed:6s%, %memory:6s%)",
    ),
];

/// `callable(ProgressIndicator): string`.
pub type IndicatorFormatter = Arc<dyn Fn(&ProgressIndicator) -> String + Send + Sync>;

thread_local! {
    /// `self::$formatters`.
    static FORMATTERS: RefCell<Option<HashMap<String, IndicatorFormatter>>> =
        const { RefCell::new(None) };
}

/// `ProgressIndicator`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $started and $finished"
)]
pub struct ProgressIndicator {
    output: SharedOutput,
    start_time: i64,
    format: Option<String>,
    message: Option<String>,
    indicator_values: Vec<String>,
    indicator_current: usize,
    finished_indicator_value: String,
    indicator_update_time: f64,
    indicator_change_interval: i64,
    started: bool,
    finished: bool,
}

impl std::fmt::Debug for ProgressIndicator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProgressIndicator")
            .field("format", &self.format)
            .field("message", &self.message)
            .field("started", &self.started)
            .finish_non_exhaustive()
    }
}

impl ProgressIndicator {
    /// `new ProgressIndicator($output, $format, $indicatorChangeInterval,
    /// $indicatorValues, $finishedIndicatorValue)`: the interval is in
    /// milliseconds (100 by default).
    pub fn new(
        output: SharedOutput,
        format: Option<&str>,
        indicator_change_interval: i64,
        indicator_values: Option<Vec<String>>,
        finished_indicator_value: Option<&str>,
    ) -> Result<Self> {
        let format = match format {
            Some(format) => format.to_owned(),
            None => determine_best_format(&output).to_owned(),
        };
        let indicator_values =
            indicator_values.unwrap_or_else(|| ["-", "\\", "|", "/"].map(str::to_owned).to_vec());
        let finished_indicator_value = finished_indicator_value.unwrap_or("✔").to_owned();

        if 2 > indicator_values.len() {
            return Err(ConsoleError::InvalidArgument(
                "Must have at least 2 indicator value characters.".to_owned(),
            ));
        }

        Ok(Self {
            output,
            start_time: clock::time(),
            format: Self::get_format_definition(&format).map(str::to_owned),
            message: None,
            indicator_values,
            indicator_current: 0,
            finished_indicator_value,
            indicator_update_time: 0.0,
            indicator_change_interval,
            started: false,
            finished: false,
        })
    }

    /// Sets the current indicator message (`setMessage()`).
    pub fn set_message(&mut self, message: Option<&str>) -> Result<()> {
        self.message = message.map(str::to_owned);

        if self.started {
            self.display()?;
        }
        Ok(())
    }

    /// Starts the indicator output (`start($message)`).
    pub fn start(&mut self, message: &str) -> Result<()> {
        if self.started {
            return Err(ConsoleError::Logic(
                "Progress indicator already started.".to_owned(),
            ));
        }

        self.message = Some(message.to_owned());
        self.started = true;
        self.finished = false;
        self.start_time = clock::time();
        #[expect(clippy::cast_precision_loss, reason = "PHP's int + float")]
        let interval = self.indicator_change_interval as f64;
        self.indicator_update_time = current_time_in_milliseconds() + interval;
        self.indicator_current = 0;

        self.display()
    }

    /// Advances the indicator (`advance()`).
    pub fn advance(&mut self) -> Result<()> {
        if !self.started {
            return Err(ConsoleError::Logic(
                "Progress indicator has not yet been started.".to_owned(),
            ));
        }

        if !self.output.with(|output| output.is_decorated()) {
            return Ok(());
        }

        let current_time = current_time_in_milliseconds();

        if current_time < self.indicator_update_time {
            return Ok(());
        }

        #[expect(clippy::cast_precision_loss, reason = "PHP's float + int")]
        let interval = self.indicator_change_interval as f64;
        self.indicator_update_time = current_time + interval;
        self.indicator_current += 1;

        self.display()
    }

    /// Finish the indicator with message (`finish($message,
    /// $finishedIndicator)`).
    pub fn finish(&mut self, message: &str, finished_indicator: Option<&str>) -> Result<()> {
        if !self.started {
            return Err(ConsoleError::Logic(
                "Progress indicator has not yet been started.".to_owned(),
            ));
        }

        if let Some(finished_indicator) = finished_indicator {
            finished_indicator.clone_into(&mut self.finished_indicator_value);
        }

        self.finished = true;
        self.message = Some(message.to_owned());
        self.display()?;
        self.output.with(|output| {
            if output.as_section().is_none() {
                output.writeln("")?;
            }
            Ok::<(), ConsoleError>(())
        })?;
        self.started = false;
        Ok(())
    }

    /// Gets the format for a given name (`getFormatDefinition()`).
    pub fn get_format_definition(name: &str) -> Option<&'static str> {
        FORMATS
            .iter()
            .find(|(format_name, _)| *format_name == name)
            .map(|(_, format)| *format)
    }

    /// Sets a placeholder formatter for a given name
    /// (`setPlaceholderFormatterDefinition()`).
    ///
    /// This method also allow you to override an existing placeholder.
    pub fn set_placeholder_formatter_definition(name: &str, callable: IndicatorFormatter) {
        FORMATTERS.with(|formatters| {
            formatters
                .borrow_mut()
                .get_or_insert_with(init_placeholder_formatters)
                .insert(name.to_owned(), callable);
        });
    }

    /// Gets the placeholder formatter for a given name
    /// (`getPlaceholderFormatterDefinition()`).
    pub fn get_placeholder_formatter_definition(name: &str) -> Option<IndicatorFormatter> {
        FORMATTERS.with(|formatters| {
            formatters
                .borrow_mut()
                .get_or_insert_with(init_placeholder_formatters)
                .get(name)
                .cloned()
        })
    }

    /// `display()`.
    fn display(&mut self) -> Result<()> {
        if VERBOSITY_QUIET == self.output.with(|output| output.get_verbosity()) {
            return Ok(());
        }

        let format = self.format.as_deref().unwrap_or("");
        let regex = placeholder_regex()?;
        let mut message = String::with_capacity(format.len());
        let mut last = 0;
        for captures in regex.captures_iter(format) {
            let captures = captures.map_err(|error| ConsoleError::Logic(error.to_string()))?;
            let (Some(whole), Some(name)) = (captures.get(0), captures.get(1)) else {
                continue;
            };
            message.push_str(&format[last..whole.start()]);
            last = whole.end();
            match Self::get_placeholder_formatter_definition(name.as_str()) {
                Some(formatter) => message.push_str(&formatter(self)),
                None => message.push_str(whole.as_str()),
            }
        }
        message.push_str(&format[last..]);

        self.overwrite(&message)
    }

    /// Overwrites a previous message to the output (`overwrite()`).
    fn overwrite(&self, message: &str) -> Result<()> {
        self.output.with(|output| {
            if let Some(section) = output.as_section() {
                section.overwrite(&[message])
            } else if output.is_decorated() {
                output.write("\x0d\x1b[2K")?;
                output.write(message)
            } else {
                output.writeln(message)
            }
        })
    }
}

/// `determineBestFormat()`.
fn determine_best_format(output: &SharedOutput) -> &'static str {
    let (verbosity, decorated) =
        output.with(|output| (output.get_verbosity(), output.is_decorated()));
    match verbosity {
        // OutputInterface::VERBOSITY_QUIET: display is disabled anyway
        VERBOSITY_VERBOSE if decorated => "verbose",
        VERBOSITY_VERBOSE => "verbose_no_ansi",
        VERBOSITY_VERY_VERBOSE | VERBOSITY_DEBUG if decorated => "very_verbose",
        VERBOSITY_VERY_VERBOSE | VERBOSITY_DEBUG => "very_verbose_no_ansi",
        _ if decorated => "normal",
        _ => "normal_no_ansi",
    }
}

/// `getCurrentTimeInMilliseconds()`: `round(microtime(true) * 1000)`.
fn current_time_in_milliseconds() -> f64 {
    (clock::microtime() * 1000.0).round()
}

/// `initPlaceholderFormatters()`.
fn init_placeholder_formatters() -> HashMap<String, IndicatorFormatter> {
    let mut formatters: HashMap<String, IndicatorFormatter> = HashMap::new();
    formatters.insert(
        "indicator".to_owned(),
        Arc::new(|indicator: &ProgressIndicator| {
            if indicator.finished {
                indicator.finished_indicator_value.clone()
            } else {
                indicator.indicator_values
                    [indicator.indicator_current % indicator.indicator_values.len()]
                .clone()
            }
        }),
    );
    formatters.insert(
        "message".to_owned(),
        Arc::new(|indicator: &ProgressIndicator| indicator.message.clone().unwrap_or_default()),
    );
    formatters.insert(
        "elapsed".to_owned(),
        Arc::new(|indicator: &ProgressIndicator| {
            #[expect(clippy::cast_precision_loss, reason = "seconds as PHP's int|float")]
            let elapsed = (clock::time() - indicator.start_time) as f64;
            Helper::format_time(elapsed, 2)
        }),
    );
    formatters.insert(
        "memory".to_owned(),
        Arc::new(|_: &ProgressIndicator| Helper::format_memory(memory_get_usage())),
    );
    formatters
}
