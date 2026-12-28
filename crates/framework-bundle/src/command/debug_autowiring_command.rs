//! Port of Symfony\Bundle\FrameworkBundle\Command\DebugAutowiringCommand.php:
//! `debug:autowiring`, which lists the classes and interfaces that can be
//! used as type-hints for autowiring.
//!
//! Reflection is the container's class registry. It records the file
//! that declares a class but not its start line, so a type has no file
//! link (`getFileLink()` gives `''`, as for a class reflection does not
//! find).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/DebugAutowiringCommand.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::string::strnatcmp;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::Definition;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::loader::lock;
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_http_kernel::kernel::KernelInterface;

use super::build_debug_container_trait::BuildDebugContainer;
use super::container_debug_command::filter_to_service_types;
use super::router_debug_command::file_link_formatter;
use super::{application_kernel, argument, constructor_error, di_error, text};
use crate::console::descriptor::descriptor::get_class_description;

/// `DebugAutowiringCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\DebugAutowiringCommand";

/// `class DebugAutowiringCommand extends ContainerDebugCommand`.
pub struct DebugAutowiringCommand {
    #[expect(
        dead_code,
        reason = "getFileLink() needs a class's start line, which the registry does not record"
    )]
    file_link_formatter: Option<FileLinkFormatter>,
    debug_container: BuildDebugContainer,
    application: Option<ApplicationHandle>,
}

impl DebugAutowiringCommand {
    /// `new DebugAutowiringCommand($name, $fileLinkFormatter)`.
    pub fn command(
        name: Option<&str>,
        file_link_formatter: Option<FileLinkFormatter>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                file_link_formatter,
                debug_container: BuildDebugContainer::default(),
                application: None,
            },
            name,
        )
    }

    /// `$this->getApplication()->getKernel()`.
    fn kernel(&self) -> Result<Arc<dyn KernelInterface>> {
        application_kernel(self.application.as_ref())
    }

    /// `getFileLink($class)`: none, as the class's start line is not
    /// known (see the module documentation).
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    fn get_file_link(&self, _class: &str) -> String {
        String::new()
    }
}

/// `preg_replace('/[^a-zA-Z0-9\x7f-\xff $]++/', '', $search)`.
fn normalize_search(search: &str) -> String {
    let bytes: Vec<u8> = search
        .bytes()
        .filter(|&b| b.is_ascii_alphanumeric() || b >= 0x7f || b == b' ' || b == b'$')
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `stripos($haystack, $needle) !== false`.
fn contains_ignoring_case(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

/// `$container->findDefinition($id)`, `None` for a
/// `ServiceNotFoundException`.
fn find_definition(container: &ContainerBuilder, id: &str) -> Result<Option<Definition>> {
    match container.find_definition(id) {
        Ok(definition) => Ok(Some(definition)),
        Err(e) if e.is(&ErrorKind::ServiceNotFound) => Ok(None),
        Err(e) => Err(di_error(&e)),
    }
}

/// `preg_replace('/ \$.*/', '', $serviceId)`.
fn type_of(service_id: &str) -> &str {
    service_id
        .find(" $")
        .map_or(service_id, |i| &service_id[..i])
}

impl DebugAutowiringCommand {
    /// The lines of `execute()` after the search, for `$serviceIds`.
    #[expect(clippy::too_many_lines, reason = "upstream's execute()")]
    fn describe(
        &self,
        io: &mut SymfonyStyle<'_>,
        container: &ContainerBuilder,
        service_ids: &[String],
        search: Option<&str>,
        all: bool,
    ) -> Result<()> {
        let registry = container.class_registry();

        let mut reverse_aliases: HashMap<String, Vec<String>> = HashMap::new();
        for (id, alias) in container.get_aliases().iter() {
            if id.starts_with('.') {
                reverse_aliases
                    .entry(alias.to_string())
                    .or_default()
                    .push(id.to_owned());
            }
        }

        io.title("Autowirable Types")?;
        io.text(&["Use the following classes & interfaces as type-hints in constructor arguments to autowire services."])?;
        io.text(&["Add <fg=magenta>#[Target('</><fg=cyan>name</><fg=magenta>')]</> to the argument to select a specific variant."])?;
        if let Some(search) = search {
            io.text(&[&format!(
                "(only showing classes/interfaces matching <comment>{search}</comment>)"
            )])?;
        }
        let mut has_alias: Vec<String> = Vec::new();
        let mut previous_id = "-".to_owned();
        let mut skip_reflection = false;
        let mut service_ids_nb = 0;
        let mut deprecated_aliases_nb = 0;
        for service_id in service_ids {
            if container.has_definition(service_id)
                && container
                    .get_definition(service_id)
                    .map_err(|e| di_error(&e))?
                    .has_tag("container.excluded")
            {
                continue;
            }
            // the alias targets a service that was removed, it is listed as is
            if find_definition(container, service_id)?.is_some_and(|d| d.is_abstract()) {
                continue;
            }
            if !all
                && container.has_alias(service_id)
                && container
                    .get_alias(service_id)
                    .map_err(|e| di_error(&e))?
                    .is_deprecated()
            {
                deprecated_aliases_nb += 1;
                continue;
            }
            let mut text = Vec::new();
            let mut description = String::new();

            let is_new_group = !service_id.starts_with(&format!("{previous_id} $"));
            if is_new_group {
                text.push(String::new());
                type_of(service_id).clone_into(&mut previous_id);
                skip_reflection = container.has_alias(&previous_id)
                    && container
                        .get_alias(&previous_id)
                        .map_err(|e| di_error(&e))?
                        .is_deprecated();
                description = if skip_reflection {
                    String::new()
                } else {
                    get_class_description(&previous_id, Some(&registry))
                };
                if !description.is_empty() && has_alias.contains(&previous_id) {
                    continue;
                }
            }

            if container.has_alias(service_id) {
                has_alias.push(service_id.clone());
                let service_alias = container.get_alias(service_id).map_err(|e| di_error(&e))?;
                let mut alias = service_alias.to_string();

                let mut target: Option<String> = None;
                let prefix = format!(".{previous_id} $");
                for id in reverse_aliases.get(&alias).into_iter().flatten() {
                    if !id.starts_with(&prefix) || !service_id.contains(" $") {
                        continue;
                    }
                    target = Some(id[previous_id.len() + 3..].to_owned());

                    let same = match (
                        container.find_definition(id),
                        container.find_definition(service_id),
                    ) {
                        (Ok(a), Ok(b)) => a.ptr_eq(&b),
                        (Err(e), _) | (_, Err(e)) => return Err(di_error(&e)),
                    };
                    if same {
                        break;
                    }
                }

                if container.has_definition(&alias) {
                    let decorated = container
                        .get_definition(&alias)
                        .map_err(|e| di_error(&e))?
                        .tag("container.decorator");
                    if let Some(Value::Array(first)) = decorated.values().next()
                        && let Some(id) = first.get(&"id".into())
                    {
                        alias = text_of(id);
                    }
                }

                let deprecated = if service_alias.is_deprecated() {
                    " <fg=magenta>[deprecated]</>"
                } else {
                    ""
                };
                let arrow = |line: &mut String| {
                    if Some(&alias) != target.as_ref() {
                        let _ = write!(line, " → <fg=cyan>{alias}</>");
                    }
                };

                if is_new_group {
                    // Build the main type line with optional file link
                    let mut type_line = format!("<fg=yellow>{previous_id}</>");
                    if !skip_reflection {
                        let file_link = self.get_file_link(&previous_id);
                        if !file_link.is_empty() {
                            type_line = format!("<fg=yellow;href={file_link}>{previous_id}</>");
                        }
                    }

                    if let Some(target) = &target {
                        // Type whose first entry is already targeted (no un-targeted base)
                        text.push(type_line);
                        if !description.is_empty() {
                            text.push(format!("  {description}"));
                        }
                        let mut target_line = format!(
                            "  <fg=magenta>#[Target('</><fg=cyan>{target}</><fg=magenta>')]</>"
                        );
                        arrow(&mut target_line);
                        target_line.push_str(deprecated);
                        text.push(target_line);
                    } else {
                        // Regular main entry: Type → alias
                        arrow(&mut type_line);
                        type_line.push_str(deprecated);
                        text.push(type_line);
                        if !description.is_empty() {
                            text.push(format!("  {description}"));
                        }
                    }
                } else {
                    // Variant entry: indented #[Target] line
                    let mut variant_line = target.as_ref().map_or_else(
                        || format!("  <fg=yellow>{service_id}</>"),
                        |target| {
                            format!(
                                "  <fg=magenta>#[Target('</><fg=cyan>{target}</><fg=magenta>')]</>"
                            )
                        },
                    );
                    arrow(&mut variant_line);
                    variant_line.push_str(deprecated);
                    text.push(variant_line);
                }
            } else if !all {
                service_ids_nb += 1;
                continue;
            } else {
                // Service without alias (shown with --all)
                let mut service_line = format!("<fg=yellow>{previous_id}</>");
                let file_link = self.get_file_link(&previous_id);
                if !file_link.is_empty() {
                    service_line = format!("<fg=yellow;href={file_link}>{previous_id}</>");
                }
                if container
                    .get_definition(service_id)
                    .map_err(|e| di_error(&e))?
                    .is_deprecated()
                {
                    service_line.push_str(" <fg=magenta>[deprecated]</>");
                }
                text.push(service_line);
                if is_new_group && !description.is_empty() {
                    text.push(format!("  {description}"));
                }
            }
            let lines: Vec<&str> = text.iter().map(String::as_str).collect();
            io.text(&lines)?;
        }

        io.new_line(1)?;

        let mut hidden = Vec::new();
        if service_ids_nb > 0 {
            hidden.push(format!(
                "{service_ids_nb} more concrete service{}",
                if service_ids_nb > 1 { "s" } else { "" }
            ));
        }
        if deprecated_aliases_nb > 0 {
            hidden.push(format!(
                "{deprecated_aliases_nb} deprecated alias{}",
                if deprecated_aliases_nb > 1 { "es" } else { "" }
            ));
        }
        if !hidden.is_empty() {
            io.text(&[&format!(
                "{} would be displayed when adding the \"--all\" option.",
                hidden.join(" and ")
            )])?;
        }
        if all {
            io.text(&["Pro-tip: use interfaces in your type-hints instead of classes to benefit from the dependency inversion principle."])?;
        }

        io.new_line(1)
    }
}

/// `(string) $value`.
fn text_of(value: &Value) -> String {
    text(value)
}

/// The container's service ids that can be types
/// (`array_filter($serviceIds, $this->filterToServiceTypes(...))`).
fn service_types(container: &ContainerBuilder, registry: &ClassRegistry) -> Vec<String> {
    container
        .get_service_ids()
        .into_iter()
        .filter(|id| filter_to_service_types(registry, id))
        .collect()
}

impl CommandHandler for DebugAutowiringCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:autowiring",
            Some("List classes/interfaces you can use for autowiring"),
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
            InputOption::new(
                "all",
                Shortcut::None,
                Some(VALUE_NONE),
                "Show also services that are not aliased, and deprecated aliases",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command displays the classes and interfaces that\n",
            "you can use as type-hints for autowiring:\n",
            "\n",
            "  <info>%command.invocation%</info>\n",
            "\n",
            "You can also pass a search term to filter the list:\n",
            "\n",
            "  <info>%command.invocation% log</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let kernel = self.kernel()?;
        let container = self
            .debug_container
            .get_container_builder(kernel.as_ref())?;
        let container = lock(&container);
        let registry = container.class_registry();
        let mut service_ids = service_types(&container, &registry);

        let search = input.get_argument("search")?;
        let search = search.is_truthy().then(|| text(&search));
        let all = input.get_option("all")?.is_truthy();

        if let Some(search) = &search {
            let search_normalized = normalize_search(search);

            service_ids.retain(|service_id| {
                contains_ignoring_case(&service_id.replace('\\', ""), &search_normalized)
                    && !service_id.starts_with('.')
            });

            if service_ids.is_empty() {
                let mut error_io = SymfonyStyle::new(input, output)?.get_error_style()?;
                error_io.error(&[&format!(
                    "No autowirable classes or interfaces found matching \"{search}\""
                )])?;

                return Ok(1);
            }
        }

        // uasort($serviceIds, 'strnatcmp')
        service_ids.sort_by(|a, b| strnatcmp(a.as_bytes(), b.as_bytes()));

        let mut io = SymfonyStyle::new(input, output)?;
        self.describe(&mut io, &container, &service_ids, search.as_deref(), all)?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("search") {
            let kernel = self.kernel()?;
            let container = self
                .debug_container
                .get_container_builder(kernel.as_ref())?;
            let container = lock(&container);
            let registry = container.class_registry();
            let ids: Vec<Value> = service_types(&container, &registry)
                .iter()
                .map(|id| Value::from(id.as_str()))
                .collect();
            suggestions.suggest_values(&ids);
        }
        Ok(())
    }
}

/// The constructor of `DebugAutowiringCommand` for a container's class
/// registry: `new DebugAutowiringCommand($name, $fileLinkFormatter)`, the
/// command as a PHP object. The metadata the registry already has
/// (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let command = (|| {
                let name = argument(arguments, 0, "name")
                    .filter(|name| !name.is_null())
                    .map(|name| text(&name));
                let formatter = file_link_formatter(
                    CLASS,
                    argument(arguments, 1, "fileLinkFormatter").as_ref(),
                )?;
                DebugAutowiringCommand::command(name.as_deref(), formatter)
            })()
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_keeps_letters_digits_spaces_and_dollars() {
        assert_eq!(
            "HttpKernelInterface",
            normalize_search("Http\\Kernel_Interface")
        );
        assert_eq!("a $b", normalize_search("a $b!"));
    }

    #[test]
    fn type_of_drops_the_named_argument() {
        assert_eq!(
            "Psr\\Log\\LoggerInterface",
            type_of("Psr\\Log\\LoggerInterface $logger")
        );
        assert_eq!("Foo", type_of("Foo"));
    }
}
