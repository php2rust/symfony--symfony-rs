//! Port of Symfony\Bundle\FrameworkBundle\Command\DebugAutoconfigurationCommand.php:
//! `debug:autoconfiguration`, which lists the classes, interfaces and
//! attributes used for autoconfiguration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/DebugAutoconfigurationCommand.php

use php2rs_compatibility_tools::value::string::strnatcmp;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_dependency_injection::parameter_bag::unescape_value;

use super::build_debug_container_trait::BuildDebugContainer;
use super::{application_kernel, di_error, text};
use crate::console::descriptor::descriptor::get_class_description;
use crate::dependency_injection::compiler::ContainerBuilderDebugDumpPass;

/// `DebugAutoconfigurationCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\DebugAutoconfigurationCommand";

/// `final class DebugAutoconfigurationCommand extends ContainerDebugCommand`.
#[derive(Debug, Default)]
pub struct DebugAutoconfigurationCommand {
    debug_container: BuildDebugContainer,
    application: Option<ApplicationHandle>,
}

/// The rule of a class or an interface.
#[derive(Debug, Clone)]
struct Rule {
    class: String,
    tags: Vec<String>,
    calls: Vec<String>,
    bindings: Vec<String>,
}

/// `getAutoconfiguration()`: the rules and the attributes.
#[derive(Debug, Clone, Default)]
struct Autoconfiguration {
    rules: Vec<Rule>,
    attributes: Vec<String>,
}

/// The strings of the list at `key`.
fn list(array: &PhpArray, key: &str) -> Vec<String> {
    array
        .get(&Key::from(key))
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |list| list.values().map(text).collect())
}

impl Autoconfiguration {
    /// The array of `ContainerBuilderDebugDumpPass::getAutoconfiguration()`.
    fn from_array(array: &PhpArray) -> Self {
        let rules = array
            .get(&Key::from("instanceof"))
            .and_then(Value::as_array)
            .into_iter()
            .flat_map(PhpArray::iter)
            .filter_map(|(class, rule)| {
                let rule = rule.as_array()?;
                Some(Rule {
                    class: String::from_utf8_lossy(&class.bytes()).into_owned(),
                    tags: list(rule, "tags"),
                    calls: list(rule, "calls"),
                    bindings: list(rule, "bindings"),
                })
            })
            .collect();
        Self {
            rules,
            attributes: list(array, "attributes"),
        }
    }
}

impl DebugAutoconfigurationCommand {
    /// `new DebugAutoconfigurationCommand()`.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }

    /// `getAutoconfiguration()`, with the container it is read from.
    fn get_autoconfiguration(&mut self) -> Result<(Autoconfiguration, SharedContainer)> {
        let kernel = application_kernel(self.application.as_ref())?;
        let shared = self
            .debug_container
            .get_container_builder(kernel.as_ref())?;

        let array = {
            let container = lock(&shared);
            if container.has_parameter(ContainerBuilderDebugDumpPass::AUTOCONFIGURATION) {
                let array = container
                    .get_parameter(ContainerBuilderDebugDumpPass::AUTOCONFIGURATION)
                    .map_err(|e| di_error(&e))?;
                match unescape_value(&array) {
                    Value::Array(array) => array,
                    _ => PhpArray::new(),
                }
            } else {
                ContainerBuilderDebugDumpPass::get_autoconfiguration(&container)
            }
        };
        Ok((Autoconfiguration::from_array(&array), shared))
    }
}

/// `describeClass($class)`.
fn describe_class(class: &str, registry: &ClassRegistry) -> Vec<String> {
    let mut lines = vec![String::new(), format!("<fg=yellow>{class}</>")];

    let description = get_class_description(class, Some(registry));
    if !description.is_empty() {
        lines.push(format!("  {description}"));
    }

    lines
}

/// `$io->text($lines)`.
fn write_text(io: &mut SymfonyStyle<'_>, lines: &[String]) -> Result<()> {
    io.text(&lines.iter().map(String::as_str).collect::<Vec<_>>())
}

impl CommandHandler for DebugAutoconfigurationCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:autoconfiguration",
            Some("List classes/interfaces and attributes used for autoconfiguration"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "search",
                Some(OPTIONAL),
                "A search filter",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command lists the classes and interfaces that\n",
            "autoconfiguration applies to, with the tags, calls and bindings they add, and the\n",
            "attributes that autoconfiguration reads:\n",
            "\n",
            "  <info>php %command.full_name%</info>\n",
            "\n",
            "You can also pass a search term to filter the list, for example by tag name:\n",
            "\n",
            "  <info>php %command.full_name% kernel.reset</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let search = input.get_argument("search")?;
        let search = search.is_truthy().then(|| text(&search));
        let mut io = SymfonyStyle::new(input, output)?;

        let (
            Autoconfiguration {
                mut rules,
                mut attributes,
            },
            container,
        ) = self.get_autoconfiguration()?;
        rules.sort_by(|a, b| strnatcmp(a.class.as_bytes(), b.class.as_bytes()));
        attributes.sort_by(|a, b| strnatcmp(a.as_bytes(), b.as_bytes()));

        if let Some(search) = &search {
            let needle = search.to_ascii_lowercase();
            let matches = |name: &String| name.to_ascii_lowercase().contains(&needle);
            rules.retain(|rule| {
                matches(&rule.class)
                    || rule
                        .tags
                        .iter()
                        .chain(&rule.calls)
                        .chain(&rule.bindings)
                        .any(matches)
            });
            attributes.retain(matches);

            if rules.is_empty() && attributes.is_empty() {
                io.get_error_style()?.error(&[&format!(
                    "No autoconfiguration rules found matching \"{search}\""
                )])?;

                return Ok(1);
            }
        }

        io.title("Autoconfiguration")?;

        if let Some(search) = &search {
            io.text(&[&format!(
                "(only showing rules matching <comment>{search}</comment>)"
            )])?;
            io.new_line(1)?;
        }

        let registry = lock(&container).class_registry();

        if !rules.is_empty() {
            io.text(&["An autoconfigured service gets the configuration listed under each class or interface that its class extends or implements."])?;

            for rule in &rules {
                let mut lines = describe_class(&rule.class, &registry);
                for tag in &rule.tags {
                    lines.push(format!("  tag <fg=cyan>{tag}</>"));
                }
                for method in &rule.calls {
                    lines.push(format!("  call <fg=cyan>{method}()</>"));
                }
                for binding in &rule.bindings {
                    lines.push(format!("  bind <fg=cyan>{binding}</>"));
                }
                write_text(&mut io, &lines)?;
            }
            io.new_line(1)?;
        }

        if !attributes.is_empty() {
            io.text(&["An autoconfigured service is also configured by the following attributes, when they are used on its class or on one of its members."])?;

            for attribute in &attributes {
                write_text(&mut io, &describe_class(attribute, &registry))?;
            }
            io.new_line(1)?;
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("search") {
            let (autoconfiguration, _) = self.get_autoconfiguration()?;
            let names: Vec<Value> = autoconfiguration
                .rules
                .iter()
                .map(|rule| rule.class.as_str())
                .chain(autoconfiguration.attributes.iter().map(String::as_str))
                .map(Value::from)
                .collect();
            suggestions.suggest_values(&names);
        }
        Ok(())
    }
}

/// The constructor of the command for a container's class registry.
pub fn register_classes(registry: &mut ClassRegistry) {
    super::add_command(registry, CLASS, |_| {
        DebugAutoconfigurationCommand::command()
    });
}
