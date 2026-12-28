//! Port of Symfony\Bundle\FrameworkBundle\Command\EventDispatcherDebugCommand.php:
//! `debug:event-dispatcher`, which displays the listeners of an event
//! dispatcher.
//!
//! The dispatchers are a service locator of event dispatcher objects
//! (`EventDispatcherObject::full`), as the container's
//! `event_dispatchers` locator holds them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/EventDispatcherDebugCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::Thrown;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::ServiceLocator;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_http_kernel::services::arc_of;

use super::{argument, di_error, text};
use crate::console::descriptor::descriptor::{Describable, DescribeOptions, DescriptorOutput};
use crate::console::helper::descriptor_helper::DescriptorHelper;

/// `EventDispatcherDebugCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\EventDispatcherDebugCommand";

/// `EventDispatcherDebugCommand::DEFAULT_DISPATCHER`.
const DEFAULT_DISPATCHER: &str = "event_dispatcher";

/// `final class EventDispatcherDebugCommand extends Command`.
pub struct EventDispatcherDebugCommand {
    dispatchers: Arc<ServiceLocator>,
}

impl EventDispatcherDebugCommand {
    /// `new EventDispatcherDebugCommand($dispatchers)`.
    pub fn command(dispatchers: Arc<ServiceLocator>) -> Result<Command> {
        Command::with_handler(Self { dispatchers }, None)
    }

    /// `$this->dispatchers->get($dispatcherServiceName)`.
    fn dispatcher(&self, name: &str) -> Result<Arc<dyn EventDispatcherInterface>> {
        let dispatcher = self.dispatchers.get(name).map_err(|e| di_error(&e))?;
        full_dispatcher_of(&dispatcher).ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "TypeError",
                format!(
                    "The \"{name}\" service is not a Symfony\\Component\\EventDispatcher\\EventDispatcherInterface, {} given",
                    dispatcher.value_name()
                ),
                0,
            ))
        })
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> Vec<String> {
        DescriptorHelper::new(None).get_formats()
    }
}

/// `searchForEvent($dispatcher, $needle)`.
fn search_for_event(dispatcher: &dyn EventDispatcherInterface, needle: &str) -> Vec<String> {
    let lc_needle = needle.to_ascii_lowercase();
    dispatcher
        .get_all_listeners()
        .into_iter()
        .map(|(event, _)| event)
        .filter(|event| event.to_ascii_lowercase().contains(&lc_needle))
        .collect()
}

impl CommandHandler for EventDispatcherDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:event-dispatcher",
            Some("Display configured listeners for an application"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let formats = Self::get_available_format_options().join("\", \"");
        command.set_definition_items(vec![
            InputArgument::new(
                "event",
                Some(OPTIONAL),
                "An event name or a part of the event name",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "dispatcher",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "To view events of a specific event dispatcher",
                Value::from(DEFAULT_DISPATCHER),
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "dispatchers",
                Shortcut::None,
                Some(VALUE_NONE),
                "To list all available event dispatchers",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!("The output format (\"{formats}\")"),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "raw",
                Shortcut::None,
                Some(VALUE_NONE),
                "To output raw description",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command displays all configured listeners:\n",
            "\n",
            "  <info>%command.invocation%</info>\n",
            "\n",
            "To get specific listeners for an event, specify its name:\n",
            "\n",
            "  <info>%command.invocation% kernel.request</info>\n",
            "\n",
            "To list all available event dispatchers:\n",
            "\n",
            "  <info>%command.invocation% --dispatchers</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>%command.invocation% --format=json</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        if input.get_option("dispatchers")?.is_truthy() {
            let rows = self
                .dispatchers
                .get_provided_services()
                .into_iter()
                .map(|(name, _)| Row::cells([Cell::from(name.as_str())]))
                .collect();
            SymfonyStyle::new(input, output)?.table(vec![Cell::from("Event Dispatcher")], rows)?;

            return Ok(0);
        }

        let dispatcher_service_name = text(&input.get_option("dispatcher")?);
        if !self.dispatchers.has(&dispatcher_service_name) {
            SymfonyStyle::new(input, output)?
                .get_error_style()?
                .error(&[&format!(
                    "Event dispatcher \"{dispatcher_service_name}\" is not available."
                )])?;

            return Ok(1);
        }

        let dispatcher = self.dispatcher(&dispatcher_service_name)?;

        let mut single_event = None;
        let mut matching_events = None;
        let event = input.get_argument("event")?;
        if event.is_truthy() {
            let event = text(&event);
            if dispatcher.has_listeners(Some(&event)) {
                single_event = Some(event);
            } else {
                // if there is no direct match, try find partial matches
                let mut events = search_for_event(&*dispatcher, &event);
                if events.is_empty() {
                    SymfonyStyle::new(input, output)?
                        .get_error_style()?
                        .warning(&[&format!(
                            "The event \"{event}\" does not have any registered listeners."
                        )])?;

                    return Ok(0);
                } else if events.len() == 1 {
                    single_event = events.pop();
                } else {
                    matching_events = Some(events);
                }
            }
        }

        let format = text(&input.get_option("format")?);
        let raw_text = input.get_option("raw")?.is_truthy();
        let events: Option<Vec<&str>> = matching_events
            .as_ref()
            .map(|events| events.iter().map(String::as_str).collect());
        let options = DescribeOptions {
            format: &format,
            raw_text,
            event: single_event.as_deref(),
            events: events.as_deref(),
            dispatcher_service_name: (dispatcher_service_name != DEFAULT_DISPATCHER)
                .then_some(dispatcher_service_name.as_str()),
            ..DescribeOptions::default()
        };

        let mut io = SymfonyStyle::new(input, output)?;
        DescriptorHelper::new(None).describe(
            &mut DescriptorOutput::Style(&mut io),
            Describable::EventDispatcher(&*dispatcher),
            &options,
        )?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("event") {
            let dispatcher_service_name = text(&input.input().get_option("dispatcher")?);
            if self.dispatchers.has(&dispatcher_service_name) {
                let dispatcher = self.dispatcher(&dispatcher_service_name)?;
                let events: Vec<Value> = dispatcher
                    .get_all_listeners()
                    .into_iter()
                    .map(|(event, _)| Value::from(event.as_str()))
                    .collect();
                suggestions.suggest_values(&events);
            }

            return Ok(());
        }

        if input.must_suggest_option_values_for("dispatcher") {
            let names: Vec<Value> = self
                .dispatchers
                .get_provided_services()
                .into_iter()
                .map(|(name, _)| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);

            return Ok(());
        }

        if input.must_suggest_option_values_for("format") {
            let formats: Vec<Value> = Self::get_available_format_options()
                .iter()
                .map(|f| Value::from(f.as_str()))
                .collect();
            suggestions.suggest_values(&formats);
        }
        Ok(())
    }
}

/// The constructor of the command for a container's class registry.
pub fn register_classes(registry: &mut ClassRegistry) {
    super::add_command(registry, CLASS, |arguments| {
        let dispatchers = argument(arguments, 0, "dispatchers").unwrap_or_default();
        let locator = arc_of::<ServiceLocator>(&dispatchers).ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::__construct(): Argument #1 ($dispatchers) must be of type Psr\\Container\\ContainerInterface, {} given",
                    dispatchers.value_name()
                ),
                0,
            ))
        })?;
        EventDispatcherDebugCommand::command(locator)
    });
}
