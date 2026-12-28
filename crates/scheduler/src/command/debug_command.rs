//! Port of Command/DebugCommand.php: `debug:scheduler` lists the schedules
//! and the next run of each recurring message.
//!
//! Upstream: symfony/scheduler Command/DebugCommand.php

use std::cmp::Ordering;
use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateDiff, DateError, DateTimeImmutable};
use php2rs_compatibility_tools::value::Value;
use symfony_clock::{DatePoint, PsrClockInterface};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, OPTIONAL};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::exception::Error;
use crate::php::default_timezone;
use crate::recurring_message::RecurringMessage;
use crate::schedule::Schedule;
use crate::schedule_provider_interface::ScheduleProviderInterface;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `ServiceProviderInterface $schedules`: name => provider, in order.
pub type Schedules = Vec<(String, Arc<dyn ScheduleProviderInterface>)>;

/// `DebugCommand` (final).
pub struct DebugCommand {
    schedules: Schedules,
    schedule_names: Vec<String>,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

impl DebugCommand {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Command\\DebugCommand";

    /// `new DebugCommand($schedules, $clock)` as a console command.
    ///
    /// # Errors
    ///
    /// What `configure()` throws.
    pub fn command(
        schedules: Schedules,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Command> {
        let schedule_names = schedules.iter().map(|(name, _)| name.clone()).collect();
        Command::with_handler(
            Self {
                schedules,
                schedule_names,
                clock,
            },
            None,
        )
    }

    /// Returns a stateful schedule's last-run time, read from its cache
    /// without populating it; anything unexpected gives `None`.
    fn get_stateful_checkpoint_time(
        schedule: &Schedule,
        name: &str,
    ) -> Result<Option<DateTimeImmutable>> {
        let Some(state) = schedule.get_state() else {
            return Ok(None);
        };

        let checkpoint = state
            .peek(&format!("scheduler_checkpoint_{name}"))
            .map_err(scheduler_error)?;

        let Value::Array(checkpoint) = checkpoint else {
            return Ok(None);
        };

        Ok(checkpoint
            .get(&0.into())
            .and_then(Value::as_object)
            .and_then(|date| date.downcast_ref::<DateTimeImmutable>())
            .cloned())
    }

    fn render_recurring_message(
        recurring_message: &RecurringMessage,
        date: &DateTimeImmutable,
        now: &DateTimeImmutable,
        all: bool,
    ) -> Result<Option<MessageRow>> {
        let trigger = recurring_message.get_trigger();

        let next = trigger.get_next_run_date(date).map_err(scheduler_error)?;
        if next.is_none() && !all {
            return Ok(None);
        }

        let provider = recurring_message.get_provider();
        let description = provider
            .to_php_string()
            .unwrap_or_else(|| provider.get_id());

        let remaining = next
            .as_ref()
            .map(|next| now.diff(next))
            .transpose()
            .map_err(|e| date_error(&e))?;

        Ok(Some(MessageRow {
            trigger: trigger.to_php_string(),
            provider: description,
            next,
            remaining,
        }))
    }
}

/// The row of a recurring message.
struct MessageRow {
    trigger: String,
    provider: String,
    next: Option<DateTimeImmutable>,
    remaining: Option<DateDiff>,
}

/// `formatDateInterval($interval)`, with the unit vocabulary of
/// `Helper::formatTime()`, which stops at days.
fn format_date_interval(diff: &DateDiff) -> String {
    let interval = &diff.interval;
    let units = [
        (interval.y, "y"),
        (interval.m, "mo"),
        (interval.d, "d"),
        (interval.h, "h"),
        (interval.i, "min"),
    ];
    let mut parts: Vec<String> = units
        .into_iter()
        .filter(|(value, _)| *value != 0)
        .map(|(value, unit)| format!("{value} {unit}"))
        .collect();

    // seconds carry the fraction, so that a sub-second interval is not
    // reported as zero
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int to float conversion of small numbers"
    )]
    let seconds = interval.s as f64 + interval.microsecond as f64 / 1e6;
    let seconds = php2rs_compatibility_tools::value::numeric::round(seconds, 3);
    if 0.0 < seconds {
        let text = format!("{seconds:.3}");
        parts.push(format!(
            "{} s",
            text.trim_end_matches('0').trim_end_matches('.')
        ));
    }

    if parts.is_empty() {
        return "0 s".to_owned();
    }

    // a next run date in the past means the schedule is overdue
    format!(
        "{}{}",
        if interval.invert { "-" } else { "" },
        parts.join(", ")
    )
}

fn date_error(error: &DateError) -> ConsoleError {
    ConsoleError::Other {
        class: error.class().to_owned(),
        message: error.message().to_owned(),
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(scheduler_error)"
)]
fn scheduler_error(error: Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class_name().to_owned(),
        message: error.message().to_owned(),
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `$a[2] <=> $b[2]` for next run dates, null first.
fn compare(a: Option<&DateTimeImmutable>, b: Option<&DateTimeImmutable>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a), Some(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
    }
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:scheduler",
            Some("List schedules and their recurring messages"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "schedule",
                Some(OPTIONAL | IS_ARRAY),
                &format!(
                    "The schedule name (one of \"{}\")",
                    self.schedule_names.join("\", \"")
                ),
                Value::Null,
                SuggestedValues::List(
                    self.schedule_names
                        .iter()
                        .map(|name| Value::from(name.as_str()))
                        .collect(),
                ),
            )?
            .add_option(
                "date",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The date to use for the next run date",
                Value::from("now"),
                SuggestedValues::None,
            )?
            .add_option(
                "all",
                Shortcut::None,
                Some(VALUE_NONE),
                "Display all recurring messages, including the terminated ones",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "sort",
                Shortcut::None,
                Some(VALUE_NONE),
                "Sort recurring messages by next run date",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> lists schedules and their recurring messages:\n",
                "\n",
                "  <info>%command.invocation%</info>\n",
                "\n",
                "Or for a specific schedule only:\n",
                "\n",
                "  <info>%command.invocation% default</info>\n",
                "\n",
                "You can also specify a date to use for the next run date:\n",
                "\n",
                "  <info>%command.invocation% --date=2025-10-18</info>\n",
                "\n",
                "To also display the terminated recurring messages, use the <info>--all</info> option:\n",
                "\n",
                "  <info>%command.invocation% --all</info>\n",
                "\n",
                "To sort the displayed recurring messages by their next run date, use the <info>--sort</info> option:\n",
                "\n",
                "  <info>%command.invocation% --sort</info>\n",
                "\n",
                "When combined with <info>--all</info>, rows with no next run date are listed first.\n",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let schedule_argument = input.get_argument("schedule")?;
        let date_option = text(&input.get_option("date")?);
        let all = input.get_option("all")?.is_truthy();
        let sort = input.get_option("sort")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;
        io.title("Scheduler")?;

        let names: Vec<String> = match &schedule_argument {
            Value::Array(names) if !names.is_empty() => names.values().map(text).collect(),
            _ => self.schedule_names.clone(),
        };
        if names.is_empty() {
            io.error(&["No schedules found."])?;

            return Ok(2);
        }

        let reference = match &self.clock {
            Some(clock) => clock.now(),
            None => DateTimeImmutable::create_from_timestamp(
                php2rs_compatibility_tools::value::clock::microtime(),
            )
            .map_err(|e| date_error(&e))?,
        };
        let date = DatePoint::new(&date_option, Some(&default_timezone()), Some(&reference))
            .map_err(|e| ConsoleError::Other {
                class: "DateMalformedStringException".to_owned(),
                message: e.to_string(),
            })?
            .into_inner();
        if date_option != "now" {
            io.comment(&[&format!(
                "All next run dates computed from {}.",
                date.format("r")
            )])?;
        }

        for name in names {
            io.section(&name)?;

            let Some((_, provider)) = self.schedules.iter().find(|(n, _)| *n == name) else {
                return Err(ConsoleError::Other {
                    class: "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException"
                        .to_owned(),
                    message: format!("Service \"{name}\" not found."),
                });
            };
            let schedule = provider.get_schedule();
            let messages = schedule.get_recurring_messages();
            if messages.is_empty() {
                io.warning(&[&format!(
                    "No recurring messages found for schedule \"{name}\"."
                )])?;

                continue;
            }
            let mut effective_date = date.clone();
            if date_option == "now"
                && let Some(checkpoint) = Self::get_stateful_checkpoint_time(&schedule, &name)?
            {
                effective_date = checkpoint;
                io.comment(&[&format!(
                    "Schedule \"{name}\" is stateful: next run dates computed from stored checkpoint {}.",
                    effective_date.format("r")
                )])?;
            }

            let mut recurring_messages = Vec::new();
            for message in &messages {
                if let Some(row) =
                    Self::render_recurring_message(message, &effective_date, &date, all)?
                {
                    recurring_messages.push(row);
                }
            }

            if sort {
                recurring_messages.sort_by(|a, b| compare(a.next.as_ref(), b.next.as_ref()));
            }

            io.table(
                vec![
                    Cell::from("Trigger"),
                    Cell::from("Provider"),
                    Cell::from("Next Run On"),
                    Cell::from("Next Run In"),
                ],
                recurring_messages
                    .into_iter()
                    .map(|row| {
                        Row::cells([
                            row.trigger,
                            row.provider,
                            row.next
                                .map_or_else(|| "-".to_owned(), |next| next.format("r")),
                            row.remaining
                                .as_ref()
                                .map_or_else(|| "-".to_owned(), format_date_interval),
                        ])
                    })
                    .collect(),
            )?;
        }

        Ok(0)
    }
}
