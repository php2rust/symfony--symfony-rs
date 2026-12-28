//! Port of Symfony\Bundle\SecurityBundle\Command\DebugFirewallCommand.php:
//! `debug:firewall`, the firewalls and, for one firewall, its config,
//! user switching, event listeners and authenticators.
//!
//! The contexts and event dispatchers are read from the containers' PHP
//! values (a firewall context, a full event dispatcher). A closure
//! listener is anonymous (`Closure()`) unless it is bound to a method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Command/DebugFirewallCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use psr_container::ContainerInterface;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::ConsoleError;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_event_dispatcher::Listener;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_security_http::authentication::AuthenticatorInterface;

use crate::security::firewall_context::FirewallContextInterface;
use crate::services::firewall_context_of;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// What a container threw, as the console reports it.
fn container_error(error: &dyn std::fmt::Display) -> ConsoleError {
    ConsoleError::Other {
        class: "Psr\\Container\\ContainerExceptionInterface".to_owned(),
        message: error.to_string(),
    }
}

fn cell(value: Option<&str>) -> Cell {
    Cell::Value(value.map_or(Value::Null, Value::from))
}

fn row<const N: usize>(cells: [Cell; N]) -> Row {
    Row::cells(cells)
}

/// `final class DebugFirewallCommand extends Command`.
pub struct DebugFirewallCommand {
    firewall_names: Vec<String>,
    contexts: Arc<dyn ContainerInterface>,
    event_dispatchers: Arc<dyn ContainerInterface>,
    authenticators: Vec<(String, Vec<Arc<dyn AuthenticatorInterface>>)>,
}

impl DebugFirewallCommand {
    /// `new DebugFirewallCommand($firewallNames, $contexts,
    /// $eventDispatchers, $authenticators)`, before it becomes a
    /// [`Command`] with [`Self::command`].
    pub fn new(
        firewall_names: Vec<String>,
        contexts: Arc<dyn ContainerInterface>,
        event_dispatchers: Arc<dyn ContainerInterface>,
        authenticators: Vec<(String, Vec<Arc<dyn AuthenticatorInterface>>)>,
    ) -> Self {
        Self {
            firewall_names,
            contexts,
            event_dispatchers,
            authenticators,
        }
    }

    /// The command.
    ///
    /// # Errors
    ///
    /// What `configure()` throws.
    pub fn command(self) -> Result<Command> {
        Command::with_handler(self, None)
    }

    /// `displayFirewallList($io)`.
    fn display_firewall_list(&self, invocation: &str, io: &mut SymfonyStyle<'_>) -> Result<()> {
        io.title("Firewalls")?;
        io.text(&["The following firewalls are defined:"])?;

        let names: Vec<&str> = self.firewall_names.iter().map(String::as_str).collect();
        io.listing(&names)?;

        io.comment(&[format!(
            "To view details of a specific firewall, re-run this command with a firewall name. (e.g. <comment>{invocation} {}</comment>)",
            self.get_example_name()
        )
        .as_str()])
    }

    /// `displayFirewallSummary($name, $context, $io)`.
    fn display_firewall_summary(
        name: &str,
        context: &dyn FirewallContextInterface,
        io: &mut SymfonyStyle<'_>,
    ) -> Result<()> {
        let Some(config) = context.get_config() else {
            return Ok(());
        };

        let yes_no = |yes: bool| cell(Some(if yes { "Yes" } else { "No" }));
        let rows = vec![
            row([cell(Some("Name")), cell(Some(name))]),
            row([cell(Some("Context")), cell(config.get_context())]),
            row([cell(Some("Lazy")), yes_no(context.is_lazy())]),
            row([cell(Some("Stateless")), yes_no(config.is_stateless())]),
            row([
                cell(Some("User Checker")),
                cell(Some(config.get_user_checker())),
            ]),
            row([cell(Some("Provider")), cell(config.get_provider())]),
            row([cell(Some("Entry Point")), cell(config.get_entry_point())]),
            row([
                cell(Some("Access Denied URL")),
                cell(config.get_access_denied_url()),
            ]),
            row([
                cell(Some("Access Denied Handler")),
                cell(config.get_access_denied_handler()),
            ]),
        ];

        io.table(vec![cell(Some("Option")), cell(Some("Value"))], rows)
    }

    /// `displaySwitchUser($context, $io)`.
    fn display_switch_user(
        context: &dyn FirewallContextInterface,
        io: &mut SymfonyStyle<'_>,
    ) -> Result<()> {
        let Some(config) = context.get_config() else {
            return Ok(());
        };
        let Some(switch_user) = config.get_switch_user() else {
            return Ok(());
        };

        io.section("User switching")?;

        // `$switchUser[$key] ?? $default`
        let option = |key: &str, default: Value| match switch_user.get(&Key::from(key)) {
            None | Some(Value::Null) => Cell::Value(default),
            Some(value) => Cell::Value(value.clone()),
        };
        io.table(
            vec![cell(Some("Option")), cell(Some("Value"))],
            vec![
                row([
                    cell(Some("Parameter")),
                    option("parameter", Value::from("")),
                ]),
                row([
                    cell(Some("Provider")),
                    option(
                        "provider",
                        config.get_provider().map_or(Value::Null, Value::from),
                    ),
                ]),
                row([cell(Some("User Role")), option("role", Value::from(""))]),
            ],
        )
    }

    /// `displayEventListeners($name, $context, $io)`.
    fn display_event_listeners(&self, name: &str, io: &mut SymfonyStyle<'_>) -> Result<()> {
        io.title(&format!("Event listeners for firewall \"{name}\""))?;

        let dispatcher_id = format!("security.event_dispatcher.{name}");

        if !self.event_dispatchers.has(dispatcher_id.as_bytes()) {
            io.text(&["No event dispatcher has been registered for this firewall."])?;

            return Ok(());
        }

        let value = self
            .event_dispatchers
            .get(dispatcher_id.as_bytes())
            .map_err(|e| container_error(&e))?;
        let dispatcher = full_dispatcher_of(&value).ok_or_else(|| ConsoleError::Other {
            class: "Error".to_owned(),
            message: "Call to undefined method getListeners()".to_owned(),
        })?;

        for (event, listeners) in dispatcher.get_all_listeners() {
            io.section(&format!("\"{event}\" event"))?;

            let rows = listeners
                .iter()
                .enumerate()
                .map(|(order, listener)| {
                    row([
                        cell(Some(&format!("#{}", order + 1))),
                        cell(Some(&format_callable(listener))),
                        Cell::Value(
                            dispatcher
                                .get_listener_priority(&event, listener)
                                .map_or(Value::Null, Value::Int),
                        ),
                    ])
                })
                .collect();

            io.table(
                vec![
                    cell(Some("Order")),
                    cell(Some("Callable")),
                    cell(Some("Priority")),
                ],
                rows,
            )?;
        }
        Ok(())
    }

    /// `displayAuthenticators($name, $io)`.
    fn display_authenticators(&self, name: &str, io: &mut SymfonyStyle<'_>) -> Result<()> {
        io.title(&format!("Authenticators for firewall \"{name}\""))?;

        let authenticators = self
            .authenticators
            .iter()
            .find(|(firewall, _)| firewall == name)
            .map_or(&[][..], |(_, authenticators)| authenticators.as_slice());

        if authenticators.is_empty() {
            io.text(&["No authenticators have been registered for this firewall."])?;

            return Ok(());
        }

        let rows = authenticators
            .iter()
            .map(|authenticator| {
                let class = Arc::clone(authenticator).traceable().map_or_else(
                    || authenticator.class().to_owned(),
                    |traceable| traceable.get_authenticator().class().to_owned(),
                );
                row([cell(Some(&class))])
            })
            .collect();
        io.table(vec![cell(Some("Classname"))], rows)
    }

    /// `getExampleName()`.
    fn get_example_name(&self) -> String {
        let name = "main";

        if self.firewall_names.iter().any(|n| n == name) {
            return name.to_owned();
        }

        // reset(): false for no names
        self.firewall_names.first().cloned().unwrap_or_default()
    }
}

/// `formatCallable($callable)` of a listener `getListeners()` gives.
fn format_callable(listener: &Listener) -> String {
    match listener {
        Listener::Closure(closure) => closure.bound_method().map_or_else(
            || "Closure()".to_owned(),
            |(class, method)| format!("{class}::{method}()"),
        ),
        Listener::Function(name, _) => format!("{name}()"),
        Listener::Method(object, method) => format!("{}::{method}()", object.class()),
        Listener::Invokable(object) => format!("{}::__invoke()", object.class()),
        Listener::Lazy(_, method) => format!("{method}()"),
    }
}

impl CommandHandler for DebugFirewallCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\SecurityBundle\\Command\\DebugFirewallCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:firewall",
            Some("Display information about your security firewall(s)"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let example_name = self.get_example_name();

        command
            .set_help(&format!(
                "The <info>%command.name%</info> command displays the firewalls that are configured
in your application:

  <info>%command.invocation%</info>

You can pass a firewall name to display more detailed information about
a specific firewall:

  <info>%command.invocation% {example_name}</info>

To include all events and event listeners for a specific firewall, use the
<info>events</info> option:

  <info>%command.invocation% --events {example_name}</info>
"
            ))
            .add_argument(
                "name",
                Some(OPTIONAL),
                &format!("A firewall name (for example \"{example_name}\")"),
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "events",
                Shortcut::None,
                Some(VALUE_NONE),
                "Include a list of event listeners (only available in combination with the \"name\" argument)",
                Value::Null,
                SuggestedValues::None,
            )?;
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let invocation = format_escaped(Invoked::Command(command), None);
        let name = input.get_argument("name")?;
        let events = input.get_option("events")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;

        if name.is_null() {
            self.display_firewall_list(&invocation, &mut io)?;

            return Ok(0);
        }
        let name = name
            .to_php_string()
            .map_or_default(|name| name.to_string_lossy().into_owned());

        let service_id = format!("security.firewall.map.context.{name}");

        if !self.contexts.has(service_id.as_bytes()) {
            io.error(&[format!(
                "Firewall {name} was not found. Available firewalls are: {}",
                self.firewall_names.join(", ")
            )
            .as_str()])?;

            return Ok(1);
        }

        let value = self
            .contexts
            .get(service_id.as_bytes())
            .map_err(|e| container_error(&e))?;
        let context = firewall_context_of(&value).ok_or_else(|| ConsoleError::Other {
            class: "TypeError".to_owned(),
            message: format!("The service \"{service_id}\" is not a firewall context."),
        })?;

        io.title(&format!("Firewall \"{name}\""))?;

        Self::display_firewall_summary(&name, &*context, &mut io)?;

        Self::display_switch_user(&*context, &mut io)?;

        if events {
            self.display_event_listeners(&name, &mut io)?;
        }

        self.display_authenticators(&name, &mut io)?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            let names: Vec<Value> = self
                .firewall_names
                .iter()
                .map(|name| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);
        }
        Ok(())
    }
}
