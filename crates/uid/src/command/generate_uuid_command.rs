//! Port of Symfony\Component\Uid\Command\GenerateUuidCommand.php:
//! `uuid:generate`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Command/GenerateUuidCommand.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;

use super::{FORMATS, Result, date_message, error, int_of, string_of};
use crate::abstract_uid::AbstractUid as _;
use crate::exception::{Class, Error};
use crate::factory::{UuidArg, UuidFactory};
use crate::uuid::Uuid;

/// `GenerateUuidCommand`.
#[derive(Debug, Clone, Default)]
pub struct GenerateUuidCommand {
    factory: UuidFactory,
}

/// What `$create` makes.
enum Create {
    Time(Option<Uuid>, DateTimeImmutable),
    Name(Option<UuidArg>, String),
    Random,
    Default,
}

impl GenerateUuidCommand {
    /// `new GenerateUuidCommand($factory)`.
    ///
    /// # Errors
    ///
    /// A definition the console refuses.
    pub fn command(factory: UuidFactory) -> Result<Command> {
        Command::with_handler(Self { factory }, None)
    }

    /// `$create()`.
    fn create(&self, create: &Create) -> crate::exception::Result<Uuid> {
        match create {
            Create::Time(node, time) => self
                .factory
                .time_based(node.clone().map(UuidArg::Uuid))?
                .create(Some(time)),
            Create::Name(namespace, name) => {
                let factory = match self.factory.name_based(namespace.clone()) {
                    Err(e) if e.class() == Class::Logic => {
                        return Err(Error::invalid_argument(
                            "Missing namespace: use the \"--namespace\" option or configure a default namespace in the underlying factory.",
                            None,
                        ));
                    }
                    other => other?,
                };
                factory.create(name.as_bytes())
            }
            Create::Random => self.factory.random_based().create(),
            Create::Default => self.factory.create(),
        }
    }
}

impl CommandHandler for GenerateUuidCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Uid\\Command\\GenerateUuidCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "uuid:generate",
            Some("Generate a UUID"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let options: [(&str, Shortcut<'_>, i64, String, Value); 7] = [
            (
                "time-based",
                Shortcut::None,
                VALUE_REQUIRED,
                "The timestamp, to generate a time-based UUID: a parsable date/time string".to_owned(),
                Value::Null,
            ),
            (
                "node",
                Shortcut::None,
                VALUE_REQUIRED,
                "The UUID whose node part should be used as the node of the generated UUID".to_owned(),
                Value::Null,
            ),
            (
                "name-based",
                Shortcut::None,
                VALUE_REQUIRED,
                "The name, to generate a name-based UUID".to_owned(),
                Value::Null,
            ),
            (
                "namespace",
                Shortcut::None,
                VALUE_REQUIRED,
                "The UUID to use at the namespace for named-based UUIDs, predefined namespaces keywords \"dns\", \"url\", \"oid\" and \"x500\" are accepted".to_owned(),
                Value::Null,
            ),
            (
                "random-based",
                Shortcut::None,
                VALUE_NONE,
                "To generate a random-based UUID".to_owned(),
                Value::Null,
            ),
            (
                "count",
                Shortcut::One("c"),
                VALUE_REQUIRED,
                "The number of UUID to generate".to_owned(),
                Value::Int(1),
            ),
            (
                "format",
                Shortcut::One("f"),
                VALUE_REQUIRED,
                format!("The UUID output format (\"{}\")", FORMATS.join("\", \"")),
                Value::string("rfc4122"),
            ),
        ];
        for (name, shortcut, mode, description, default) in options {
            command.add_option(
                name,
                shortcut,
                Some(mode),
                &description,
                default,
                SuggestedValues::None,
            )?;
        }
        command.set_help(concat!(
            "The <info>%command.name%</info> generates a UUID.\n",
            "\n",
            "    <info>%command.invocation%</info>\n",
            "\n",
            "To generate a time-based UUID:\n",
            "\n",
            "    <info>%command.invocation% --time-based=now</info>\n",
            "\n",
            "To specify a time-based UUID's node:\n",
            "\n",
            "    <info>%command.invocation% --time-based=@1613480254 --node=fb3502dc-137e-4849-8886-ac90d07f64a7</info>\n",
            "\n",
            "To generate a name-based UUID:\n",
            "\n",
            "    <info>%command.invocation% --name-based=foo</info>\n",
            "\n",
            "To specify a name-based UUID's namespace:\n",
            "\n",
            "    <info>%command.invocation% --name-based=bar --namespace=fb3502dc-137e-4849-8886-ac90d07f64a7</info>\n",
            "\n",
            "To generate a random-based UUID:\n",
            "\n",
            "    <info>%command.invocation% --random-based</info>\n",
            "\n",
            "To generate several UUIDs:\n",
            "\n",
            "    <info>%command.invocation% --count=10</info>\n",
            "\n",
            "To output a specific format:\n",
            "\n",
            "    <info>%command.invocation% --format=base58</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let time = string_of(&input.get_option("time-based")?);
        let node = string_of(&input.get_option("node")?);
        let name = string_of(&input.get_option("name-based")?);
        let namespace = string_of(&input.get_option("namespace")?);
        let random = matches!(input.get_option("random-based")?, Value::Bool(true));

        if usize::from(time.is_some()) + usize::from(name.is_some()) + usize::from(random) > 1 {
            return error(
                input,
                output,
                "Only one of \"--time-based\", \"--name-based\" or \"--random-based\" can be provided at a time.",
            );
        }
        if time.is_none() && node.is_some() {
            return error(
                input,
                output,
                "Option \"--node\" can only be used with \"--time-based\".",
            );
        }
        if name.is_none() && namespace.is_some() {
            return error(
                input,
                output,
                "Option \"--namespace\" can only be used with \"--name-based\".",
            );
        }

        let create = match create_of(time, node, name, namespace, random) {
            Ok(create) => create,
            Err(message) => return error(input, output, &message),
        };

        let format = string_of(&input.get_option("format")?).unwrap_or_default();
        if !FORMATS.contains(&format.as_str()) {
            return error(
                input,
                output,
                &format!(
                    "Invalid format \"{format}\", supported formats are \"{}\".",
                    FORMATS.join("\", \"")
                ),
            );
        }

        let count = int_of(&input.get_option("count")?);
        for _ in 0..count {
            let uuid = match self.create(&create) {
                Ok(uuid) => uuid,
                Err(e) => return error(input, output, e.message()),
            };
            let text = match format.as_str() {
                "base32" => uuid.to_base32(),
                "base58" => uuid.to_base58(),
                _ => uuid.to_rfc4122(),
            };
            output.writeln(&text)?;
        }
        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&FORMATS.map(Value::string));
        }
        Ok(())
    }
}

/// What `execute()` creates from the options, or the error message of an
/// invalid node, timestamp or namespace.
fn create_of(
    time: Option<String>,
    node: Option<String>,
    name: Option<String>,
    namespace: Option<String>,
    random: bool,
) -> std::result::Result<Create, String> {
    Ok(if let Some(time) = time {
        let node = match node {
            None => None,
            Some(node) => match Uuid::from_string(node.as_bytes()) {
                Ok(uuid) => Some(uuid),
                Err(e) => {
                    return Err(format!("Invalid node \"{node}\": {}", e.message()));
                }
            },
        };
        match DateTimeImmutable::new(&time, None) {
            Ok(at) => Create::Time(node, at),
            Err(e) => {
                return Err(format!(
                    "Invalid timestamp \"{time}\": {}",
                    date_message(&e)
                ));
            }
        }
    } else if let Some(name) = name {
        let namespace = match namespace {
            // `$namespace &&`: "" and "0" are passed on as strings
            Some(text)
                if !text.is_empty()
                    && text != "0"
                    && !["dns", "url", "oid", "x500"].contains(&text.as_str()) =>
            {
                match Uuid::from_string(text.as_bytes()) {
                    Ok(uuid) => Some(UuidArg::Uuid(uuid)),
                    Err(e) => {
                        return Err(format!("Invalid namespace \"{text}\": {}", e.message()));
                    }
                }
            }
            other => other.map(UuidArg::String),
        };
        Create::Name(namespace, name)
    } else if random {
        Create::Random
    } else {
        Create::Default
    })
}
