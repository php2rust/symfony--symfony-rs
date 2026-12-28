//! Port of Symfony\Component\Form\Command\DebugCommand.php: `debug:form`,
//! the form types, type extensions and guessers, the options of a type or
//! the definition of one option.
//!
//! A class exists when it is a form type the registry can make (a ported
//! core type or one registered with `form_registry::register_type`) or a
//! class the program declared (`php::declare_class`). The core types are
//! those of `CoreExtension::loadTypes()`. The `FileLinkFormatter` argument
//! is not ported (no links are written).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Command/DebugCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::console::descriptor::descriptor::{form_error, key_string};
use crate::console::descriptor::{Describable, DescribeOptions};
use crate::console::helper::DescriptorHelper;
use crate::extension::core::core_extension::core_extension;
use crate::form_registry::is_type_class;
use crate::form_registry_interface::FormRegistryInterface;
use crate::php;

/// `DebugCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Command\\DebugCommand";

/// `#[AsCommand(name: 'debug:form', ...)]`.
const NAME: &str = "debug:form";
const DESCRIPTION: &str = "Display form type information";

/// The command's help (upstream's heredoc).
const HELP: &str = include_str!("debug_command_help.txt");

/// `class DebugCommand`.
pub struct DebugCommand {
    form_registry: Arc<dyn FormRegistryInterface>,
    namespaces: Vec<String>,
    types: Vec<String>,
    extensions: Vec<String>,
    guessers: Vec<String>,
    data_class_types: Vec<String>,
}

impl std::fmt::Debug for DebugCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugCommand")
            .field("namespaces", &self.namespaces)
            .field("types", &self.types)
            .finish_non_exhaustive()
    }
}

/// `class_exists($class)`: a type class or a declared class.
fn class_exists(class: &str) -> bool {
    is_type_class(class) || php::class_exists(class)
}

/// `ucfirst()`.
fn ucfirst(name: &str) -> String {
    let mut bytes = name.as_bytes().to_vec();
    if let Some(first) = bytes.first_mut() {
        first.make_ascii_uppercase();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `sort($list)` of strings.
fn sort_strings(list: &mut [String]) {
    list.sort_by(|a, b| ops::compare(&Value::from(a.as_str()), &Value::from(b.as_str())));
}

/// `findAlternatives($name, $collection)`.
fn find_alternatives(name: &str, collection: &[String]) -> Vec<String> {
    let mut alternatives: Vec<(String, f64)> = Vec::new();
    for item in collection {
        let lev = php2rs_compatibility_tools::value::string::levenshtein(
            name.as_bytes(),
            item.as_bytes(),
        );
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP compares the distance with strlen($name) / 3 as floats"
        )]
        let (lev, third) = (lev as f64, name.len() as f64 / 3.0);
        if lev <= third || item.contains(name) {
            match alternatives.iter_mut().find(|(i, _)| i == item) {
                Some(slot) => slot.1 -= lev,
                None => alternatives.push((item.clone(), lev)),
            }
        }
    }

    let threshold = 1e3;
    alternatives.retain(|(_, lev)| *lev < 2.0 * threshold);
    // ksort($alternatives, \SORT_NATURAL | \SORT_FLAG_CASE)
    alternatives.sort_by(|(a, _), (b, _)| {
        php2rs_compatibility_tools::value::string::strnatcasecmp(a.as_bytes(), b.as_bytes())
    });

    alternatives.into_iter().map(|(item, _)| item).collect()
}

/// "Did you mean this?" or "Did you mean one of these?", then the
/// alternatives.
fn did_you_mean(message: &mut String, alternatives: &[String]) {
    if alternatives.is_empty() {
        return;
    }
    if alternatives.len() == 1 {
        message.push_str("\n\nDid you mean this?\n    ");
    } else {
        message.push_str("\n\nDid you mean one of these?\n    ");
    }
    message.push_str(&alternatives.join("\n    "));
}

impl DebugCommand {
    /// `new DebugCommand($formRegistry, $namespaces, $types, $extensions,
    /// $guessers, dataClassTypes: $dataClassTypes)`: `namespaces`
    /// defaults to the core types' namespace.
    pub fn command(
        form_registry: Arc<dyn FormRegistryInterface>,
        namespaces: Option<Vec<String>>,
        types: Vec<String>,
        extensions: Vec<String>,
        guessers: Vec<String>,
        data_class_types: Vec<String>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                form_registry,
                namespaces: namespaces.unwrap_or_else(|| {
                    vec!["Symfony\\Component\\Form\\Extension\\Core\\Type".to_owned()]
                }),
                types,
                extensions,
                guessers,
                data_class_types,
            },
            None,
        )
    }

    /// `getFqcnTypeClass($input, $io, $shortClassName)`.
    fn get_fqcn_type_class(
        &mut self,
        io: &mut SymfonyStyle<'_>,
        short_class_name: &str,
    ) -> Result<String> {
        let classes = self.get_fqcn_type_classes(short_class_name);

        if classes.is_empty() {
            let mut message = format!(
                "Could not find type \"{short_class_name}\" into the following namespaces:\n    {}",
                self.namespaces.join("\n    ")
            );

            let mut all_types = get_core_types()?;
            all_types.extend(self.types.iter().cloned());
            all_types.extend(self.data_class_types.iter().cloned());
            did_you_mean(
                &mut message,
                &find_alternatives(short_class_name, &all_types),
            );

            return Err(ConsoleError::InvalidArgument(message));
        }
        if classes.len() == 1 {
            return Ok(classes[0].clone());
        }
        if !io.input().is_interactive() {
            return Err(ConsoleError::InvalidArgument(format!(
                "The type \"{short_class_name}\" is ambiguous.\n\nDid you mean one of these?\n    {}.",
                classes.join("\n    ")
            )));
        }

        let choices = PhpArray::list(classes.iter().map(|c| Value::from(c.as_str())));
        let choice = io.choice(
            &format!(
                "The type \"{short_class_name}\" is ambiguous.\n\nSelect one of the following form types to display its information:"
            ),
            choices,
            Value::from(classes[0].as_str()),
            false,
        )?;
        Ok(choice
            .to_php_string()
            .map_or_default(|c| c.to_string_lossy().into_owned()))
    }

    /// `getFqcnTypeClasses($shortClassName)`.
    fn get_fqcn_type_classes(&mut self, short_class_name: &str) -> Vec<String> {
        let mut classes = Vec::new();
        sort_strings(&mut self.namespaces);
        for namespace in &self.namespaces {
            let candidates = [
                format!("{namespace}\\{short_class_name}"),
                format!("{namespace}\\{}", ucfirst(short_class_name)),
                format!("{namespace}\\{}Type", ucfirst(short_class_name)),
            ];
            if let Some(fqcn) = candidates.into_iter().find(|fqcn| class_exists(fqcn)) {
                classes.push(fqcn);
            } else if let Some(stem) = short_class_name.strip_suffix("type") {
                let fqcn = format!("{namespace}\\{}", ucfirst(&format!("{stem}Type")));
                if class_exists(&fqcn) {
                    classes.push(fqcn);
                }
            }
        }

        classes
    }

    /// `filterTypesByDeprecated($types)`.
    fn filter_types_by_deprecated(&self, types: &[String]) -> Result<Vec<String>> {
        let mut types_with_deprecated_options = Vec::new();
        for class in types {
            let options_resolver = self
                .form_registry
                .get_type(class)
                .and_then(|t| t.get_options_resolver())
                .map_err(|e| form_error(&e))?;
            if options_resolver
                .get_defined_options()
                .into_iter()
                .any(|option| options_resolver.is_deprecated(option))
            {
                types_with_deprecated_options.push(class.clone());
            }
        }

        Ok(types_with_deprecated_options)
    }

    /// `completeOptions($class, $suggestions)`.
    fn complete_options(
        &mut self,
        class: &str,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        let mut class = class.to_owned();
        if !is_type_class(&class) {
            let classes = self.get_fqcn_type_classes(&class);

            if classes.len() == 1 {
                class.clone_from(&classes[0]);
            }
        }

        if !self.form_registry.has_type(&class) {
            return Ok(());
        }

        let resolved_type = self
            .form_registry
            .get_type(&class)
            .map_err(|e| form_error(&e))?;
        let options = resolved_type
            .get_options_resolver()
            .map_err(|e| form_error(&e))?
            .get_defined_options();
        suggestions.suggest_values(&options.iter().map(Key::to_value).collect::<Vec<_>>());
        Ok(())
    }
}

/// `getCoreTypes()`: the classes of `CoreExtension::loadTypes()`, sorted.
///
/// # Errors
///
/// What `loadTypes()` throws.
pub fn get_core_types() -> Result<Vec<String>> {
    use crate::abstract_extension::ExtensionLoader as _;

    let core_types = core_extension()
        .loader()
        .load_types()
        .map_err(|e| form_error(&e))?;
    let mut core_types: Vec<String> = core_types.iter().map(|t| t.class().to_owned()).collect();
    sort_strings(&mut core_types);

    Ok(core_types)
}

/// `getAvailableFormatOptions()`.
fn get_available_format_options() -> Vec<String> {
    DescriptorHelper::new().get_formats()
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            NAME,
            Some(DESCRIPTION),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "class",
                Some(OPTIONAL),
                "The form type class",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_argument(
                "option",
                Some(OPTIONAL),
                "The form type option",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "show-deprecated",
                Shortcut::None,
                Some(VALUE_NONE),
                "Display deprecated options in form types",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The output format (\"{}\")",
                    get_available_format_options().join("\", \"")
                ),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .set_help(HELP.trim_end_matches('\n'));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let class = input.get_argument("class")?;
        let option = input.get_argument("option")?;
        let show_deprecated = input.get_option("show-deprecated")?.is_truthy();
        let format = input
            .get_option("format")?
            .to_php_string()
            .map(|f| f.to_string_lossy().into_owned());
        let mut io = SymfonyStyle::new(input, output)?;

        let mut options = DescribeOptions::default();
        let resolved_type;
        let options_resolver;
        let object = if let Some(class) = class.to_php_string().filter(|_| !class.is_null()) {
            let mut class = class.to_string_lossy().into_owned();
            if !is_type_class(&class) && !self.data_class_types.contains(&class) {
                class = self.get_fqcn_type_class(&mut io, &class)?;
            }
            resolved_type = self
                .form_registry
                .get_type(&class)
                .map_err(|e| form_error(&e))?;

            if let Some(option) = option.to_php_string().filter(|_| option.is_truthy()) {
                let option = option.to_string_lossy().into_owned();
                options_resolver = resolved_type
                    .get_options_resolver()
                    .map_err(|e| form_error(&e))?;

                if !options_resolver.is_defined(option.as_str()) {
                    let mut message = format!(
                        "Option \"{option}\" is not defined in \"{}\".",
                        resolved_type.get_inner_type().class()
                    );
                    let defined: Vec<String> = options_resolver
                        .get_defined_options()
                        .iter()
                        .map(key_string)
                        .collect();
                    did_you_mean(&mut message, &find_alternatives(&option, &defined));

                    return Err(ConsoleError::InvalidArgument(message));
                }

                options.type_ = Some(resolved_type.get_inner_type());
                options.option = Some(option);
                Describable::OptionsResolver(&options_resolver)
            } else {
                Describable::ResolvedFormType(&*resolved_type)
            }
        } else {
            options.core_types = get_core_types()?;
            options.service_types = self
                .types
                .iter()
                .filter(|t| !options.core_types.contains(t))
                .cloned()
                .collect();
            options.data_class_types.clone_from(&self.data_class_types);
            if show_deprecated {
                options.core_types = self.filter_types_by_deprecated(&options.core_types)?;
                options.service_types = self.filter_types_by_deprecated(&options.service_types)?;
            }
            options.extensions.clone_from(&self.extensions);
            options.guessers.clone_from(&self.guessers);
            for list in [
                &mut options.core_types,
                &mut options.service_types,
                &mut options.data_class_types,
                &mut options.extensions,
                &mut options.guessers,
            ] {
                sort_strings(list);
            }
            Describable::Defaults
        };

        let mut helper = DescriptorHelper::new();
        options.format = format;
        options.show_deprecated = show_deprecated;
        helper.describe(&mut io, object, &options)?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("class") {
            let mut values = get_core_types()?;
            values.extend(self.types.iter().cloned());
            values.extend(self.data_class_types.iter().cloned());
            suggestions.suggest_values(
                &values
                    .iter()
                    .map(|v| Value::from(v.as_str()))
                    .collect::<Vec<_>>(),
            );

            return Ok(());
        }

        if input.must_suggest_argument_values_for("option") {
            let class = input.input().get_argument("class")?;
            if let Some(class) = class.to_php_string().filter(|_| !class.is_null()) {
                self.complete_options(&class.to_string_lossy(), suggestions)?;

                return Ok(());
            }
        }

        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(
                &get_available_format_options()
                    .iter()
                    .map(|v| Value::from(v.as_str()))
                    .collect::<Vec<_>>(),
            );
        }

        Ok(())
    }
}
