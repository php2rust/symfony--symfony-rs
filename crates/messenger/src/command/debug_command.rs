//! Port of Symfony\Component\Messenger\Command\DebugCommand.php:
//! `debug:messenger`.
//!
//! PHP reads the doc comments and the hierarchy of the classes by
//! reflection; here they are the ones of the class table
//! (`symfony_type_info::class_table`). The `#[AsMessage]` attributes are
//! given by the caller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/DebugCommand.php

use std::cmp::Ordering;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_type_info::class_table;

use super::Result;
use super::abstract_failed_messages_command::runtime;
use crate::handler::{HandlersLocator, MessageClass};
use crate::transport::sender::{AsMessageMap, SendersLocator};

/// A handler of a message: its service id and its options.
pub type HandlerMapping = (String, PhpArray);

/// A bus and the handlers of each message class it dispatches.
pub type BusEntry = (String, Vec<(String, Vec<HandlerMapping>)>);

/// The handlers of each message class, by bus.
pub type BusMapping = Vec<BusEntry>;

/// Transports or senders, by message type.
type ByType = Vec<(String, Vec<String>)>;

/// The service id of a middleware and its class.
pub type MiddlewareClass = (String, Option<String>);

/// What `MessengerPass` tells about the routing of the messages and the
/// middleware of the buses.
#[derive(Debug, Clone, Default)]
pub struct DebugRouting {
    /// `$sendersMap`: the configured senders of the message types.
    pub senders_map: Vec<(String, Vec<String>)>,
    /// `$senderAliases`: the service id of each transport.
    pub sender_aliases: Vec<(String, String)>,
    /// `$attributeMessages`: the message classes with an `#[AsMessage]`
    /// attribute, with their transports.
    pub attribute_messages: Vec<(String, Vec<String>)>,
    /// `$failureTransports`: the failure transport of each transport.
    pub failure_transports: Vec<(String, String)>,
    /// `$handlerTransports`: the transports that handlers declare for a
    /// message type.
    pub handler_transports: Vec<(String, Vec<String>)>,
    /// `$middleware`: the service id and the class of the middleware of
    /// each bus, in the order they are called.
    pub middleware: Vec<(String, Vec<MiddlewareClass>)>,
}

/// The rules of each transport: a message type, and where it comes from.
type RulesByTransport = Vec<(String, Vec<(String, Option<Source>)>)>;

/// Where a routing rule comes from, when not from the configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Attribute,
    Handler,
}

/// `DebugCommand`.
pub struct DebugCommand {
    mapping: BusMapping,
    routing: DebugRouting,
    attributes: AsMessageMap,
}

impl DebugCommand {
    /// `new DebugCommand($mapping, $sendersMap, $senderAliases,
    /// $attributeMessages, $failureTransports, $handlerTransports,
    /// $middleware)`; `attributes` are the `#[AsMessage]` attributes of the
    /// classes.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        mapping: BusMapping,
        routing: DebugRouting,
        attributes: AsMessageMap,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                mapping,
                routing,
                attributes,
            },
            None,
        )
    }

    fn bus_names(&self) -> String {
        self.mapping
            .iter()
            .map(|(bus, _)| bus.as_str())
            .collect::<Vec<_>>()
            .join("\", \"")
    }

    /// `array_flip($this->senderAliases)[$sender] ?? $sender`.
    fn transport_name(&self, sender: &str) -> String {
        self.routing
            .sender_aliases
            .iter()
            .rfind(|(_, id)| id == sender)
            .map_or_else(|| sender.to_owned(), |(alias, _)| alias.clone())
    }

    /// Whether `$senderAliases` has the transport, as an alias or as a
    /// service id; without aliases, nothing is known.
    fn is_configured(&self, transport: &str) -> bool {
        let aliases = &self.routing.sender_aliases;
        aliases.is_empty()
            || aliases
                .iter()
                .any(|(alias, id)| alias == transport || id == transport)
    }

    /// `getTransportNamesForMessage($message)`.
    fn get_transport_names_for_message(&self, message: &str) -> Vec<String> {
        let Some(class) = message_class(message) else {
            return Vec::new();
        };

        let senders =
            SendersLocator::get_sender_aliases(&class, &self.routing.senders_map, &self.attributes);
        let mut transport_names = Vec::new();
        for sender_alias in senders
            .into_iter()
            .chain(self.get_handler_transports_for_message(&class))
        {
            push_new(&mut transport_names, self.transport_name(&sender_alias));
        }
        transport_names.sort_by(|a, b| compare(a, b));

        transport_names
    }

    /// `getHandlerTransportsForMessage($message)`.
    fn get_handler_transports_for_message(&self, class: &MessageClass) -> Vec<String> {
        let mut transports = Vec::new();
        for r#type in HandlersLocator::list_types_for_class(class) {
            for transport in of_type(&self.routing.handler_transports, &r#type) {
                push_new(&mut transports, transport.clone());
            }
        }
        transports
    }

    /// `hasConfigurationRouting($message)`.
    fn has_configuration_routing(&self, class: &MessageClass) -> bool {
        HandlersLocator::list_types_for_class(class)
            .iter()
            .any(|r#type| !of_type(&self.routing.senders_map, r#type).is_empty())
    }

    /// `displayMiddleware($io, $bus)`.
    fn display_middleware(&self, io: &mut SymfonyStyle<'_>, bus: &str) -> Result<()> {
        let middleware = self
            .routing
            .middleware
            .iter()
            .find(|(name, _)| name == bus)
            .map_or(&[][..], |(_, middleware)| middleware);
        if middleware.is_empty() {
            io.text(&["No middleware registered."])?;
            io.new_line(1)?;

            return Ok(());
        }

        let mut table_rows = Vec::new();
        for (id, class) in middleware {
            table_rows.push(Row::cells([format!("<fg=cyan>{id}</fg=cyan>")]));
            let Some(class) = class else {
                continue;
            };
            if class != id {
                table_rows.push(Row::cells([format!("    <info>{class}</>")]));
            }
            let description = get_class_description(class);
            if !description.is_empty() {
                table_rows.push(Row::cells([format!("    <comment>{description}</>")]));
            }
        }

        io.text(&["The following middleware are called, in this order:"])?;
        io.new_line(1)?;
        io.table(Vec::new(), table_rows)
    }

    /// The rows of one message and its handlers.
    fn message_rows(
        &self,
        message: &str,
        handlers: &[&HandlerMapping],
        is_inspected: bool,
        table_rows: &mut Vec<Row>,
    ) {
        let description = get_class_description(message);
        if !description.is_empty() {
            table_rows.push(Row::cells([format!(
                "<comment>{}</>",
                OutputFormatter::escape(&description)
            )]));
        }

        table_rows.push(Row::cells([format!(
            "<fg=cyan>{}</fg=cyan>",
            OutputFormatter::escape(message)
        )]));
        for (handler, options) in handlers {
            table_rows.push(Row::cells([format!(
                "    handled by <info>{}</>{}",
                OutputFormatter::escape(handler),
                OutputFormatter::escape(&format_conditions(options, handler))
            )]));
            let handler_description = get_class_description(handler);
            if !handler_description.is_empty() {
                table_rows.push(Row::cells([format!(
                    "               <comment>{}</>",
                    OutputFormatter::escape(&handler_description)
                )]));
            }

            if let Some(from_transport) = option(options, "from_transport")
                && !self.is_configured(&from_transport)
            {
                table_rows.push(Row::cells([format!(
                    "               <fg=red>transport \"{from_transport}\" is not configured</>"
                )]));
            }
        }

        if handlers.is_empty() {
            table_rows.push(Row::cells(["    <comment>not handled</>"]));
        }

        let transport_names = self.get_transport_names_for_message(message);
        for transport_name in &transport_names {
            table_rows.push(Row::cells([format!(
                "    routed to <info>{transport_name}</>"
            )]));
        }
        if transport_names.is_empty() && is_inspected {
            table_rows.push(Row::cells(["    <comment>not routed</>"]));
        }
        table_rows.push(Row::cells([""]));
    }

    /// `displayTransportRules($io, $messageClass)`.
    fn display_transport_rules(
        &self,
        io: &mut SymfonyStyle<'_>,
        message_class: Option<&MessageClass>,
    ) -> Result<()> {
        let rules_by_transport = message_class.map_or_else(
            || self.get_rules_by_transport(),
            |class| self.get_rules_by_transport_for_message(class),
        );
        if rules_by_transport.is_empty() && message_class.is_none() {
            return Ok(());
        }

        io.section("Transports")?;
        io.info(&["TransportNamesStamp can override this routing at dispatch time."])?;

        if rules_by_transport.is_empty() {
            return io.text(&[if self.routing.sender_aliases.is_empty() {
                "No transports are configured."
            } else {
                "No routing rules apply to this message."
            }]);
        }

        for (transport_name, rules) in &rules_by_transport {
            let mut lines = vec![format!("<fg=cyan>{transport_name}</>")];
            if rules.is_empty() {
                lines.push("    <comment>No routing rules.</>".to_owned());
            }
            for (rule, source) in rules {
                lines.push(format!("    {}", format_routing_rule(rule, *source)));
            }
            if let Some(failure_transport) = self.get_failure_transport_name(transport_name) {
                lines.push(format!(
                    "    failed messages are routed to <info>{failure_transport}</>"
                ));
            }
            io.writeln_all(&lines, 0)?;
            io.new_line(1)?;
        }
        Ok(())
    }

    /// `getRulesByTransport(null)`.
    fn get_rules_by_transport(&self) -> RulesByTransport {
        let routing = &self.routing;
        let mut rules_by_transport: RulesByTransport = Vec::new();
        for (alias, _) in &routing.sender_aliases {
            rules_of(&mut rules_by_transport, alias);
        }

        for (rule, senders) in &routing.senders_map {
            for sender in senders {
                rules_of(&mut rules_by_transport, &self.transport_name(sender))
                    .push((rule.clone(), None));
            }
        }

        for (message, transports) in &routing.attribute_messages {
            let class = message_class(message).unwrap_or_else(|| MessageClass {
                name: message.clone(),
                ..MessageClass::default()
            });
            if self.has_configuration_routing(&class) {
                continue;
            }

            for transport in transports {
                push_new(
                    rules_of(&mut rules_by_transport, &self.transport_name(transport)),
                    (message.clone(), Some(Source::Attribute)),
                );
            }
        }

        for (rule, transports) in &routing.handler_transports {
            for transport in transports {
                push_new(
                    rules_of(&mut rules_by_transport, &self.transport_name(transport)),
                    (rule.clone(), Some(Source::Handler)),
                );
            }
        }

        rules_by_transport.sort_by(|(a, _), (b, _)| compare(a, b));
        for (_, rules) in &mut rules_by_transport {
            rules.sort_by(|(a, _), (b, _)| compare(a, b));
        }

        rules_by_transport
    }

    /// `getRulesByTransportForMessage($messageClass, $serviceToAlias)`.
    fn get_rules_by_transport_for_message(&self, class: &MessageClass) -> RulesByTransport {
        let routing = &self.routing;
        let effective =
            SendersLocator::get_sender_aliases(class, &routing.senders_map, &self.attributes);
        let types = HandlersLocator::list_types_for_class(class);
        let mut rules_by_transport: RulesByTransport = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        let mut add = |seen: &mut Vec<String>, rule: &str, alias: &str, source: Option<Source>| {
            if !seen.iter().any(|other| other == alias) {
                rules_of(&mut rules_by_transport, &self.transport_name(alias))
                    .push((rule.to_owned(), source));
                seen.push(alias.to_owned());
            }
        };

        if self.has_configuration_routing(class) {
            for rule in &types {
                if rule.ends_with('*') && !seen.is_empty() {
                    continue;
                }

                for sender_alias in of_type(&routing.senders_map, rule) {
                    if effective.contains(sender_alias) {
                        add(&mut seen, rule, sender_alias, None);
                    }
                }
            }
        } else {
            for rule in class.hierarchy() {
                for sender_alias in self.attributes.transports(&rule) {
                    if effective.contains(&sender_alias) {
                        add(&mut seen, &rule, &sender_alias, Some(Source::Attribute));
                    }
                }
            }
        }

        for rule in &types {
            for sender_alias in of_type(&routing.handler_transports, rule) {
                add(&mut seen, rule, sender_alias, Some(Source::Handler));
            }
        }

        rules_by_transport.sort_by(|(a, _), (b, _)| compare(a, b));

        rules_by_transport
    }

    /// `getFailureTransportName($transportName)`.
    fn get_failure_transport_name(&self, transport_name: &str) -> Option<String> {
        self.routing
            .failure_transports
            .iter()
            .find(|(transport, _)| transport == transport_name)
            .filter(|(_, failure)| !matches!(failure.as_str(), "" | "0"))
            .map(|(_, failure)| self.transport_name(failure))
            .filter(|failure| failure != transport_name)
    }
}

/// `$map[$type] ?? []`.
fn of_type<'a>(map: &'a ByType, r#type: &str) -> &'a [String] {
    map.iter()
        .find(|(name, _)| name == r#type)
        .map_or(&[], |(_, items)| items)
}

/// `$rulesByTransport[$transportName]`, made when it is missing.
fn rules_of<'a>(
    rules: &'a mut RulesByTransport,
    transport_name: &str,
) -> &'a mut Vec<(String, Option<Source>)> {
    let index = rules
        .iter()
        .position(|(name, _)| name == transport_name)
        .unwrap_or_else(|| {
            rules.push((transport_name.to_owned(), Vec::new()));
            rules.len() - 1
        });
    &mut rules[index].1
}

fn push_new<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// PHP's `$a <=> $b` of strings.
fn compare(a: &str, b: &str) -> Ordering {
    php2rs_compatibility_tools::value::ops::compare(&Value::from(a), &Value::from(b))
}

/// The declared class or interface of that name.
fn message_class(name: &str) -> Option<MessageClass> {
    let entry = class_table::get(name)?;
    (class_table::class_exists(name) || class_table::interface_exists(name)).then(|| MessageClass {
        name: entry.info.name.clone(),
        parents: entry.info.parents.clone(),
        interfaces: entry.info.interfaces.clone(),
    })
}

/// `getClassDescription($class)`.
fn get_class_description(class: &str) -> String {
    class_table::get(class)
        .and_then(|entry| entry.source.doc_comment.as_deref().map(class_description))
        .unwrap_or_default()
}

/// An option of a handler, as a string.
fn option(options: &PhpArray, name: &str) -> Option<String> {
    options
        .get(&name.into())
        .filter(|value| !value.is_null())
        .and_then(Value::to_php_string)
        .map(|value| value.to_string_lossy().into_owned())
}

/// `getHandlersForMessage($message, $handlersByMessage)`: the handlers of
/// every type of the class, each once.
fn get_handlers_for_message<'a>(
    class: &MessageClass,
    handlers_by_message: &'a [(String, Vec<HandlerMapping>)],
) -> Vec<&'a HandlerMapping> {
    let mut handlers = Vec::new();
    let mut seen = Vec::new();
    for r#type in HandlersLocator::list_types_for_class(class) {
        for (_, of_type) in handlers_by_message.iter().filter(|(t, _)| *t == r#type) {
            for handler in of_type {
                let (id, options) = handler;
                let name = format!(
                    "{id}::{}@{}",
                    option(options, "method").as_deref().unwrap_or("__invoke"),
                    option(options, "alias").unwrap_or_default()
                );
                if !seen.contains(&name) {
                    seen.push(name);
                    handlers.push(handler);
                }
            }
        }
    }
    handlers
}

/// `formatRoutingRule($rule, $source)`.
fn format_routing_rule(rule: &str, source: Option<Source>) -> String {
    let mut descriptions = Vec::new();
    if rule == "*" {
        descriptions.push("fallback for messages with no other route");
    } else if rule.ends_with("\\*") {
        descriptions.push("namespace");
    } else if class_table::interface_exists(rule) {
        descriptions.push("interface, matches implementers");
    }

    match source {
        Some(Source::Attribute) => descriptions.push("from #[AsMessage]"),
        Some(Source::Handler) => descriptions.push("from #[AsMessageHandler]"),
        None => {}
    }

    if descriptions.is_empty() {
        rule.to_owned()
    } else {
        format!("{rule} ({})", descriptions.join(", "))
    }
}

/// `formatConditions($options, $serviceId)`.
fn format_conditions(options: &PhpArray, service_id: &str) -> String {
    let mut options = options.clone();
    // the alias MessengerPass generates is the service id, which is already displayed as the handler
    if options
        .get(&"alias".into())
        .and_then(Value::to_php_string)
        .is_some_and(|alias| alias.as_bytes() == service_id.as_bytes())
    {
        options.remove(&"alias".into());
    }

    if options.is_empty() {
        return String::new();
    }

    let options_mapping: Vec<String> = options
        .iter()
        .map(|(key, value)| {
            let value = value
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let key = match key {
                php2rs_compatibility_tools::value::Key::Int(i) => i.to_string(),
                php2rs_compatibility_tools::value::Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            format!("{key}={value}")
        })
        .collect();

    format!(" (when {})", options_mapping.join(", "))
}

/// PHP's `\s`: space, `\t`, `\n`, `\v`, `\f`, `\r`.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// The end of the whitespace run starting at `from`.
fn space_run_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .iter()
        .position(|&b| !is_space(b))
        .map_or(bytes.len(), |offset| from + offset)
}

/// The start of the first match of `#\n\s*\*\s*[\n@]#`.
fn first_tag_or_paragraph(bytes: &[u8]) -> Option<usize> {
    (0..bytes.len()).find(|&start| {
        if bytes[start] != b'\n' {
            return false;
        }
        let star = space_run_end(bytes, start + 1);
        if bytes.get(star) != Some(&b'*') {
            return false;
        }
        let end = space_run_end(bytes, star + 1);
        bytes[star + 1..end].contains(&b'\n') || bytes.get(end) == Some(&b'@')
    })
}

/// `preg_replace('#\s*\n\s*\*\s*#', ' ', $text)`.
fn join_lines(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if is_space(bytes[i]) {
            let end = space_run_end(bytes, i);
            if bytes[i..end].contains(&b'\n') && bytes.get(end) == Some(&b'*') {
                out.push(b' ');
                i = space_run_end(bytes, end + 1);
                continue;
            }
            out.extend_from_slice(&bytes[i..end]);
            i = end;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// PHP's `trim()` characters.
const fn is_trimmed(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b)
}

/// `getClassDescription()` of a doc comment: its first paragraph, on one
/// line; empty when it starts with a tag.
fn class_description(doc_comment: &str) -> String {
    let bytes = doc_comment.as_bytes();
    if doc_comment.is_empty() {
        return String::new();
    }
    // substr($docComment, 3, -2)
    let body = if bytes.len() > 5 {
        &bytes[3..bytes.len() - 2]
    } else {
        &[][..]
    };
    let first = first_tag_or_paragraph(body).map_or(body, |end| &body[..end]);

    let trimmed_start = first
        .iter()
        .position(|&b| !is_trimmed(b))
        .map_or(&[][..], |start| &first[start..]);
    if trimmed_start.starts_with(b"@") {
        return String::new();
    }

    let joined = join_lines(first);
    let start = joined.iter().position(|&b| !is_trimmed(b));
    let end = joined.iter().rposition(|&b| !is_trimmed(b));
    match (start, end) {
        (Some(start), Some(end)) => String::from_utf8_lossy(&joined[start..=end]).into_owned(),
        _ => String::new(),
    }
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\DebugCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:messenger",
            Some("List messages you can dispatch using the message buses"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "bus",
                Some(OPTIONAL),
                &format!("The bus id (one of \"{}\")", self.bus_names()),
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "message",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "A message FQCN to inspect",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "middleware",
                Shortcut::None,
                Some(VALUE_NONE),
                "Display the middleware of each bus",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command displays all messages that can be\n",
                "dispatched using the message buses, their handlers, routing rules and\n",
                "failure transports:\n",
                "\n",
                "  <info>%command.invocation%</info>\n",
                "\n",
                "Or for a specific bus only:\n",
                "\n",
                "  <info>%command.invocation% command_bus</info>\n",
                "\n",
                "Or inspect what happens when dispatching a specific message:\n",
                "\n",
                "  <info>%command.invocation% --message='App\\Message\\MyMessage'</info>\n",
                "\n",
                "Or display the middleware of each bus, in the order they are called:\n",
                "\n",
                "  <info>%command.invocation% --middleware</info>\n",
                "\n",
                "Routing is based on configuration and #[AsMessage] attributes.\n",
                "TransportNamesStamp can override this routing at dispatch time.\n",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let bus = input.get_argument("bus")?;
        let message = input.get_option("message")?;
        let show_middleware = input.get_option("middleware")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;
        io.title("Messenger")?;

        let message = if message.is_null() {
            None
        } else {
            let name = message
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let name = name.trim_start_matches('\\');
            let Some(class) = message_class(name) else {
                return Err(runtime(format!("Message class \"{name}\" does not exist.")));
            };
            Some((name.to_owned(), class))
        };

        let mapping: Vec<&BusEntry> = if bus.is_truthy() {
            let bus = bus
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let Some(entry) = self.mapping.iter().find(|(name, _)| *name == bus) else {
                return Err(runtime(format!(
                    "Bus \"{bus}\" does not exist. Known buses are \"{}\".",
                    self.bus_names()
                )));
            };
            vec![entry]
        } else {
            self.mapping.iter().collect()
        };

        for (bus, handlers_by_message) in mapping {
            io.section(&OutputFormatter::escape(bus))?;

            if show_middleware {
                self.display_middleware(&mut io, bus)?;
            }

            let mut table_rows = Vec::new();
            if let Some((name, class)) = &message {
                let handlers = get_handlers_for_message(class, handlers_by_message);
                self.message_rows(name, &handlers, true, &mut table_rows);
            } else {
                for (message, handlers) in handlers_by_message {
                    let handlers: Vec<&HandlerMapping> = handlers.iter().collect();
                    self.message_rows(message, &handlers, false, &mut table_rows);
                }
            }

            if table_rows.is_empty() {
                io.warning(&[&format!("No handled message found in bus \"{bus}\".")])?;
            } else {
                io.text(&["The following messages can be dispatched:"])?;
                io.new_line(1)?;
                io.table(Vec::new(), table_rows)?;
            }
        }

        self.display_transport_rules(&mut io, message.as_ref().map(|(_, class)| class))?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("bus") {
            suggestions.suggest_values(
                &self
                    .mapping
                    .iter()
                    .map(|(bus, _)| Value::from(bus.as_str()))
                    .collect::<Vec<_>>(),
            );
        }

        if input.must_suggest_option_values_for("message") {
            let routing = &self.routing;
            let mut messages: Vec<String> = Vec::new();
            for message in routing
                .senders_map
                .iter()
                .chain(&routing.attribute_messages)
                .chain(&routing.handler_transports)
                .map(|(message, _)| message)
                .chain(
                    self.mapping
                        .iter()
                        .flat_map(|(_, handlers)| handlers.iter().map(|(message, _)| message)),
                )
            {
                if message_class(message).is_some() {
                    push_new(&mut messages, message.clone());
                }
            }
            messages.sort_by(|a, b| compare(a, b));

            suggestions.suggest_values(&messages.into_iter().map(Value::from).collect::<Vec<_>>());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::class_description;

    /// What PHP 8.4.27 gives for these doc comments.
    #[test]
    fn descriptions_of_doc_comments() {
        assert_eq!(
            "Used whenever a test needs to show a message with a class description.",
            class_description(
                "/**\n * Used whenever a test needs to show a message with a class description.\n */"
            )
        );
        assert_eq!("", class_description("/** @internal */"));
        assert_eq!(
            "First line second line.",
            class_description("/**\n * First line\n * second line.\n *\n * Details.\n */")
        );
        assert_eq!(
            "Summary",
            class_description("/**\n * Summary\n * @author Someone\n */")
        );
        assert_eq!(
            "Spaced",
            class_description("/**\n  *   Spaced\n\n *  @tag x\n */")
        );
        assert_eq!("One line", class_description("/** One line */"));
    }
}
