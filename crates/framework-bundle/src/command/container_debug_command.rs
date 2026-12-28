//! Port of Symfony\Bundle\FrameworkBundle\Command\ContainerDebugCommand.php:
//! `debug:container`, which displays the services, tags, parameters and
//! env vars of the application's container.
//!
//! The container is built again by [`BuildDebugContainer`]. The style of
//! the error output (`getErrorStyle()`) is a new one for the questions
//! asked before the description, and another one after it: what the
//! first one wrote is not seen by the second one when it adds its blank
//! lines.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/ContainerDebugCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::string::strnatcmp;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::class_metadata::{ClassKind, ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::{ContainerBuilder, EnvFormat};
use symfony_dependency_injection::container_interface::ContainerProtected;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::loader::lock;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_http_kernel::kernel::KernelInterface;

use super::build_debug_container_trait::BuildDebugContainer;
use super::{application_kernel, constructor_error, di_error, text};
use crate::console::descriptor::descriptor::{Describable, DescribeOptions, DescriptorOutput};
use crate::console::helper::descriptor_helper::DescriptorHelper;

/// `ContainerDebugCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\ContainerDebugCommand";

/// `class ContainerDebugCommand extends Command`.
pub struct ContainerDebugCommand {
    debug_container: BuildDebugContainer,
    application: Option<ApplicationHandle>,
}

impl ContainerDebugCommand {
    /// `new ContainerDebugCommand()`.
    pub fn command() -> Result<Command> {
        Command::with_handler(
            Self {
                debug_container: BuildDebugContainer::default(),
                application: None,
            },
            None,
        )
    }

    /// `$this->getApplication()->getKernel()`.
    fn kernel(&self) -> Result<Arc<dyn KernelInterface>> {
        application_kernel(self.application.as_ref())
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> Vec<String> {
        DescriptorHelper::new(None).get_formats()
    }
}

/// An option's value as a string, or `None` when it is falsy.
fn truthy_text(value: &Value) -> Option<String> {
    value.is_truthy().then(|| text(value))
}

/// `validateInput($input)`.
fn validate_input(input: &Input) -> Result<()> {
    let mut options_count = 0;
    for option in ["tags", "tag", "parameters", "parameter"] {
        if input.get_option(option)?.is_truthy() {
            options_count += 1;
        }
    }

    let name = input.get_argument("name")?;
    if !name.is_null() && options_count > 0 {
        return Err(ConsoleError::InvalidArgument(
            "The options tags, tag, parameters & parameter cannot be combined with the service name argument.".to_owned(),
        ));
    }
    if name.is_null() && options_count > 1 {
        return Err(ConsoleError::InvalidArgument(
            "The options tags, tag, parameters & parameter cannot be combined together.".to_owned(),
        ));
    }
    Ok(())
}

/// `natsort($values)` then `array_values()`.
fn natsort(mut values: Vec<String>) -> Vec<String> {
    values.sort_by(|a, b| strnatcmp(a.as_bytes(), b.as_bytes()));
    values
}

/// `$io->choice($question, $choices)`.
fn choose(io: &mut SymfonyStyle<'_>, question: &str, choices: &[String]) -> Result<String> {
    let choices = PhpArray::list(choices.iter().map(|c| Value::from(c.as_str())));
    Ok(text(&io.choice(question, choices, Value::Null, false)?))
}

/// `findProperServiceName($input, $io, $container, $name, $showHidden)`.
fn find_proper_service_name(
    input: &mut Input,
    output: &mut dyn OutputInterface,
    container: &ContainerBuilder,
    name: &str,
    show_hidden: bool,
) -> Result<String> {
    let name = name.trim_start_matches('\\');

    if container.has(name) || !input.is_interactive() {
        return Ok(name.to_owned());
    }

    let matching_services = find_service_ids_containing(container, name, show_hidden);
    if matching_services.is_empty() {
        return Err(ConsoleError::InvalidArgument(format!(
            "No services found that match \"{name}\"."
        )));
    }

    if matching_services.len() == 1 {
        return Ok(matching_services[0].clone());
    }

    let matching_services = natsort(matching_services);
    let mut io = SymfonyStyle::new(input, output)?.get_error_style()?;
    choose(
        &mut io,
        "Select one of the following services to display its information",
        &matching_services,
    )
}

/// `findProperTagName($input, $io, $container, $tagName)`.
fn find_proper_tag_name(
    input: &mut Input,
    output: &mut dyn OutputInterface,
    container: &ContainerBuilder,
    tag_name: &str,
) -> Result<String> {
    if container.find_tags().iter().any(|tag| tag == tag_name) || !input.is_interactive() {
        return Ok(tag_name.to_owned());
    }

    let matching_tags = find_tags_containing(container, tag_name);
    if matching_tags.is_empty() {
        return Err(ConsoleError::InvalidArgument(format!(
            "No tags found that match \"{tag_name}\"."
        )));
    }

    if matching_tags.len() == 1 {
        return Ok(matching_tags[0].clone());
    }

    let matching_tags = natsort(matching_tags);
    let mut io = SymfonyStyle::new(input, output)?.get_error_style()?;
    choose(
        &mut io,
        "Select one of the following tags to display its information",
        &matching_tags,
    )
}

/// `stripos($haystack, $needle) !== false`.
fn contains_ignoring_case(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

/// `findServiceIdsContaining($container, $name, $showHidden)`.
fn find_service_ids_containing(
    container: &ContainerBuilder,
    name: &str,
    show_hidden: bool,
) -> Vec<String> {
    let mut found_service_ids = Vec::new();
    let mut found_service_ids_ignoring_backslashes = Vec::new();
    for service_id in container.get_service_ids() {
        if !show_hidden && service_id.starts_with('.') {
            continue;
        }
        if !show_hidden
            && container.has_definition(&service_id)
            && container
                .get_definition(&service_id)
                .is_ok_and(|definition| definition.has_tag("container.excluded"))
        {
            continue;
        }
        if contains_ignoring_case(&service_id.replace('\\', ""), name) {
            found_service_ids_ignoring_backslashes.push(service_id.clone());
        }
        if name.is_empty() || contains_ignoring_case(&service_id, name) {
            found_service_ids.push(service_id);
        }
    }

    if found_service_ids.is_empty() {
        found_service_ids_ignoring_backslashes
    } else {
        found_service_ids
    }
}

/// `findTagsContaining($container, $tagName)`.
fn find_tags_containing(container: &ContainerBuilder, tag_name: &str) -> Vec<String> {
    container
        .find_tags()
        .into_iter()
        .filter(|tag| tag.contains(tag_name))
        .collect()
}

/// A byte of `[a-zA-Z_\x7f-\xff]`.
const fn is_label_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f
}

/// A byte of `[a-zA-Z0-9_\x7f-\xff]`.
const fn is_label_char(b: u8) -> bool {
    is_label_start(b) || b.is_ascii_digit()
}

/// `(?&V)`: a PHP label.
fn is_label(bytes: &[u8]) -> bool {
    bytes.split_first().is_some_and(|(first, rest)| {
        is_label_start(*first) && rest.iter().all(|b| is_label_char(*b))
    })
}

/// `filterToServiceTypes($serviceId)`: whether the id can be a type,
/// classes and interfaces looked up in the container's class registry.
pub fn filter_to_service_types(registry: &ClassRegistry, service_id: &str) -> bool {
    // filter out things that could not be valid class names
    // `^(?&V)(?:\\(?&V))*+(?: \$(?&V))?$`
    let (class, variable) = match service_id.split_once(" $") {
        Some((class, variable)) => (class, Some(variable)),
        None => (service_id, None),
    };
    let valid = class.split('\\').all(|part| is_label(part.as_bytes()))
        && variable.is_none_or(|v| is_label(v.as_bytes()));
    if !valid {
        return false;
    }

    // if the id has a \, assume it is a class
    if service_id.contains('\\') {
        return true;
    }

    // class_exists($serviceId) || interface_exists($serviceId, false)
    registry
        .class(service_id)
        .is_some_and(|class| class.kind != ClassKind::Trait)
}

/// `$container->has($id)`, `get()`'s `ServiceNotFoundException` for an id
/// starting with `@` given again with the id without it as alternative,
/// and `ParameterNotFoundException` for the requested parameter as
/// `InvalidArgumentException`: the `catch` blocks of `execute()`, for
/// the lookups `describe()` makes.
fn check_describable(
    container: &mut ContainerBuilder,
    options: &DescribeOptions<'_>,
) -> Result<()> {
    if options.env_vars || options.group_by.is_some() {
        return Ok(());
    }
    if let Some(id) = options.id {
        if container.has_definition(id) || container.has_alias(id) || id == "service_container" {
            return Ok(());
        }
        if let Err(e) = container.get(id, InvalidBehavior::Exception)
            && e.is(&ErrorKind::ServiceNotFound)
            && let Some(not_found) = e.id()
            && let Some(alternative) = not_found.strip_prefix('@')
        {
            return Err(di_error(&Error::service_not_found(
                not_found,
                e.source_id().map(str::to_owned),
                vec![alternative.to_owned()],
                None,
            )));
        }
        return Ok(());
    }
    if let Some(parameter) = options.parameter
        && let Err(e) = container.get_parameter(parameter)
        && e.parameter_not_found_fields()
            .is_some_and(|f| f.key == parameter)
    {
        return Err(ConsoleError::InvalidArgument(format!(
            "You have requested a non-existent parameter \"{parameter}\"."
        )));
    }
    Ok(())
}

/// The deprecation message of a deprecated service or alias, for the
/// warning after a `txt` description.
fn deprecation_warning(container: &ContainerBuilder, id: &str) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    if container.has_definition(id) {
        let definition = container.get_definition(id).map_err(|e| di_error(&e))?;
        if definition.is_deprecated() {
            warnings.push(definition.deprecation(id).map_or_else(
                || format!("The \"{id}\" service is deprecated."),
                |deprecation| deprecation.message,
            ));
        }
    }
    if container.has_alias(id) {
        let alias = container.get_alias(id).map_err(|e| di_error(&e))?;
        if alias.is_deprecated() {
            warnings.push(alias.deprecation(id).map_or_else(
                || format!("The \"{id}\" alias is deprecated."),
                |deprecation| deprecation.message,
            ));
        }
    }
    Ok(warnings)
}

impl CommandHandler for ContainerDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:container",
            Some("Display current services for an application"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's option list and help text"
    )]
    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let flag = |name: &str, description: &str| {
            InputOption::new(
                name,
                Shortcut::None,
                Some(VALUE_NONE),
                description,
                Value::Null,
                SuggestedValues::None,
            )
            .map(Into::into)
        };
        let required = |name: &str, description: &str, default: Value| {
            InputOption::new(
                name,
                Shortcut::None,
                Some(VALUE_REQUIRED),
                description,
                default,
                SuggestedValues::None,
            )
            .map(Into::into)
        };
        let formats = Self::get_available_format_options().join("\", \"");
        command.set_definition_items(vec![
            InputArgument::new(
                "name",
                Some(OPTIONAL),
                "A service name (foo)",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            flag("show-hidden", "Show hidden (internal) services")?,
            required("tag", "Show all services with a specific tag", Value::Null)?,
            flag("tags", "Display tagged services for an application")?,
            required(
                "parameter",
                "Display a specific parameter for an application",
                Value::Null,
            )?,
            flag("parameters", "Display parameters for an application")?,
            flag(
                "types",
                "Display types (classes/interfaces) available in the container",
            )?,
            required(
                "env-var",
                "Display a specific environment variable used in the container",
                Value::Null,
            )?,
            flag(
                "env-vars",
                "Display environment variables used in the container",
            )?,
            required(
                "format",
                &format!("The output format (\"{formats}\")"),
                Value::from("txt"),
            )?,
            flag("raw", "To output raw description")?,
            flag(
                "deprecations",
                "Display deprecations generated when compiling and warming up the container",
            )?,
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command displays all configured <comment>public</comment> services:\n",
            "\n",
            "  <info>%command.invocation%</info>\n",
            "\n",
            "To see deprecations generated during container compilation and cache warmup, use the <info>--deprecations</info> option:\n",
            "\n",
            "  <info>%command.invocation% --deprecations</info>\n",
            "\n",
            "To get specific information about a service, specify its name:\n",
            "\n",
            "  <info>%command.invocation% validator</info>\n",
            "\n",
            "To see available types that can be used for autowiring, use the <info>--types</info> flag:\n",
            "\n",
            "  <info>%command.invocation% --types</info>\n",
            "\n",
            "To see environment variables used by the container, use the <info>--env-vars</info> flag:\n",
            "\n",
            "  <info>%command.invocation% --env-vars</info>\n",
            "\n",
            "Display a specific environment variable by specifying its name with the <info>--env-var</info> option:\n",
            "\n",
            "  <info>%command.invocation% --env-var=APP_ENV</info>\n",
            "\n",
            "Use the --tags option to display tagged <comment>public</comment> services grouped by tag:\n",
            "\n",
            "  <info>%command.invocation% --tags</info>\n",
            "\n",
            "Find all services with a specific tag by specifying the tag name with the <info>--tag</info> option:\n",
            "\n",
            "  <info>%command.invocation% --tag=form.type</info>\n",
            "\n",
            "Use the <info>--parameters</info> option to display all parameters:\n",
            "\n",
            "  <info>%command.invocation% --parameters</info>\n",
            "\n",
            "Display a specific parameter by specifying its name with the <info>--parameter</info> option:\n",
            "\n",
            "  <info>%command.invocation% --parameter=kernel.debug</info>\n",
            "\n",
            "By default, internal services are hidden. You can display them\n",
            "using the <info>--show-hidden</info> flag:\n",
            "\n",
            "  <info>%command.invocation% --show-hidden</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>%command.invocation% --format=json</info>",
        ));
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "upstream's execute()")]
    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        validate_input(input)?;
        let kernel = self.kernel()?;
        let container = self
            .debug_container
            .get_container_builder(kernel.as_ref())?;

        let name_argument = input.get_argument("name")?;
        let tag_option = input.get_option("tag")?;
        let parameter_option = input.get_option("parameter")?;
        let env_var_option = input.get_option("env-var")?;
        let show_hidden = input.get_option("show-hidden")?.is_truthy();
        let format = text(&input.get_option("format")?);
        let raw_text = input.get_option("raw")?.is_truthy();
        let deprecations_flag = input.get_option("deprecations")?.is_truthy();

        let mut env_vars = false;
        let mut name = None;
        let mut types = false;
        let mut parameters = None;
        let mut parameter = None;
        let mut group_by = None;
        let mut tag = None;
        let mut id = None;
        let mut deprecations = false;
        if input.get_option("env-vars")?.is_truthy() {
            env_vars = true;
        } else if let Some(env_var) = truthy_text(&env_var_option) {
            env_vars = true;
            name = Some(env_var);
        } else if input.get_option("types")?.is_truthy() {
            types = true;
        } else if input.get_option("parameters")?.is_truthy() {
            let mut builder = lock(&container);
            let parameter_bag = builder.get_parameter_bag().clone();
            let mut resolved = PhpArray::new();
            for (k, v) in parameter_bag.all() {
                let value = builder
                    .resolve_env_placeholders(v.clone(), &EnvFormat::Placeholder, None)
                    .map_err(|e| di_error(&e))?;
                resolved.insert(k.clone(), value);
            }
            let mut object = ParameterBag::new(&resolved).map_err(|e| di_error(&e))?;
            for (k, deprecation) in parameter_bag.all_deprecated() {
                object
                    .deprecate(
                        k,
                        &deprecation.package,
                        &deprecation.version,
                        Some(&deprecation.message),
                    )
                    .map_err(|e| di_error(&e))?;
            }
            parameters = Some(object);
        } else if let Some(value) = truthy_text(&parameter_option) {
            parameter = Some(value);
        } else if input.get_option("tags")?.is_truthy() {
            group_by = Some("tags");
        } else if let Some(value) = truthy_text(&tag_option) {
            let builder = lock(&container);
            tag = Some(find_proper_tag_name(input, output, &builder, &value)?);
        } else if let Some(value) = truthy_text(&name_argument) {
            let builder = lock(&container);
            id = Some(find_proper_service_name(
                input,
                output,
                &builder,
                &value,
                show_hidden,
            )?);
        } else if deprecations_flag {
            deprecations = true;
        }

        let registry = lock(&container).class_registry();
        let filter = |service_id: &str| filter_to_service_types(&registry, service_id);
        let options = DescribeOptions {
            format: &format,
            raw_text,
            show_hidden,
            name: name.as_deref(),
            env_vars,
            tag: tag.as_deref(),
            group_by,
            id: id.as_deref(),
            parameter: parameter.as_deref(),
            deprecations,
            filter: types.then_some(&filter as &dyn Fn(&str) -> bool),
            is_debug: kernel.is_debug(),
            ..DescribeOptions::default()
        };

        let interactive = input.is_interactive();
        let mut io = SymfonyStyle::new(input, output)?;
        let mut helper = DescriptorHelper::new(None);

        if let Some(parameters) = &parameters {
            helper.describe(
                &mut DescriptorOutput::Style(&mut io),
                Describable::ParameterBag(parameters),
                &options,
            )?;
        } else {
            check_describable(&mut lock(&container), &options)?;
            helper.describe(
                &mut DescriptorOutput::Style(&mut io),
                Describable::SharedContainerBuilder(&container),
                &options,
            )?;
        }

        let mut error_io = io.get_error_style()?;
        if let Some(id) = options.id {
            if format == "txt" {
                let warnings = deprecation_warning(&lock(&container), id)?;
                for warning in warnings {
                    error_io.warning(&[warning.as_str()])?;
                }
            }

            let booted = kernel.get_container().map_err(|e| di_error(&e))?;
            let removed = booted
                .as_container()
                .map_or_else(Vec::new, ContainerProtected::get_removed_ids);
            if removed.iter().any(|removed_id| removed_id == id) {
                error_io.note(&[&format!(
                    "The \"{id}\" service or alias has been removed or inlined when the container was compiled."
                )])?;
            }
        }

        if !name_argument.is_truthy()
            && !tag_option.is_truthy()
            && !parameter_option.is_truthy()
            && !env_vars
            && interactive
        {
            let invocation = format_escaped(Invoked::Command(command), None);
            if group_by.is_some() {
                error_io.comment(&[&format!("To search for a specific tag, re-run this command with a search term. (e.g. <comment>{invocation} --tag=form.type</comment>)")])?;
            } else if parameters.is_some() {
                error_io.comment(&[&format!("To search for a specific parameter, re-run this command with a search term. (e.g. <comment>{invocation} --parameter=kernel.debug</comment>)")])?;
            } else if !deprecations_flag {
                error_io.comment(&[&format!("To search for a specific service, re-run this command with a search term. (e.g. <comment>{invocation} log</comment>)")])?;
            }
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
            let formats: Vec<Value> = Self::get_available_format_options()
                .iter()
                .map(|f| Value::from(f.as_str()))
                .collect();
            suggestions.suggest_values(&formats);

            return Ok(());
        }

        let kernel = self.kernel()?;
        let container = self
            .debug_container
            .get_container_builder(kernel.as_ref())?;
        let options = input.input();
        let option = |name: &str| options.get_option(name).map(|v| v.is_truthy());

        if input.must_suggest_argument_values_for("name")
            && !option("tag")?
            && !option("tags")?
            && !option("parameter")?
            && !option("parameters")?
            && !option("env-var")?
            && !option("env-vars")?
            && !option("types")?
            && !option("deprecations")?
        {
            let ids = find_service_ids_containing(
                &lock(&container),
                input.get_completion_value(),
                option("show-hidden")?,
            );
            let ids: Vec<Value> = ids.iter().map(|id| Value::from(id.as_str())).collect();
            suggestions.suggest_values(&ids);

            return Ok(());
        }

        if input.must_suggest_option_values_for("tag") {
            let tags: Vec<Value> = lock(&container)
                .find_tags()
                .iter()
                .map(|tag| Value::from(tag.as_str()))
                .collect();
            suggestions.suggest_values(&tags);

            return Ok(());
        }

        if input.must_suggest_option_values_for("parameter") {
            let names: Vec<Value> = lock(&container)
                .get_parameter_bag()
                .all()
                .keys()
                .map(|key| match key {
                    php2rs_compatibility_tools::value::array::Key::Int(i) => Value::Int(*i),
                    php2rs_compatibility_tools::value::array::Key::Str(s) => {
                        Value::String(s.clone())
                    }
                })
                .collect();
            suggestions.suggest_values(&names);
        }
        Ok(())
    }
}

/// The constructor of `ContainerDebugCommand` for a container's class
/// registry: `new ContainerDebugCommand()`, the command as a PHP object.
/// The metadata the registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|_arguments: &PhpArray| {
            let command = ContainerDebugCommand::command().map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natsort_sorts_naturally() {
        assert_eq!(
            natsort(vec!["a10".to_owned(), "a9".to_owned(), "a1".to_owned()]),
            vec!["a1".to_owned(), "a9".to_owned(), "a10".to_owned()]
        );
    }

    #[test]
    fn filter_accepts_class_names_and_named_arguments() {
        let registry = ClassRegistry::default();
        assert!(filter_to_service_types(&registry, "Foo\\Bar"));
        assert!(filter_to_service_types(&registry, "Foo\\Bar $baz"));
        assert!(!filter_to_service_types(&registry, "foo.bar"));
        assert!(!filter_to_service_types(&registry, "Foo\\"));
        assert!(!filter_to_service_types(&registry, "unknown"));
    }
}
