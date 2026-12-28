//! Port of Symfony\Bundle\FrameworkBundle\Command\ConfigDebugCommand.php:
//! `debug:config`, which dumps the current configuration of an
//! extension.
//!
//! `compileContainer()` builds the container on the booted kernel with
//! new bundles (the port does not clone the kernel; PHP's clone gets new
//! bundles when it boots); the container reads env vars from the
//! kernel's `$_ENV` and `$_SERVER`, and through the running container's
//! env var processors (the constructor's argument) for their prefixes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/ConfigDebugCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::json::{
    self, JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES,
    JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::Processor;
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Compiler, ValidateEnvPlaceholdersPass};
use symfony_dependency_injection::container_builder::{
    ContainerBuilder, EnvFormat, LocatorEnvVarResolver,
};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_dependency_injection::parameter_bag::unescape_value;
use symfony_http_kernel::kernel::KernelInterface;

use super::abstract_config_command::{
    config_error, find_extension, get_doc_url, has_configuration, list_bundles,
    list_non_bundle_extensions, logic_exception, resolve_aliased_path, validate_configuration,
};
use super::build_debug_container_trait::BuildDebugContainer;
use super::{application_kernel, argument, constructor_error, di_error, text};

/// `ConfigDebugCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\ConfigDebugCommand";

/// `class ConfigDebugCommand extends AbstractConfigCommand`.
pub struct ConfigDebugCommand {
    /// `$envVarProcessors`.
    env_var_processors: Value,
    debug_container: BuildDebugContainer,
    application: Option<ApplicationHandle>,
}

impl ConfigDebugCommand {
    /// `new ConfigDebugCommand($envVarProcessors)`.
    pub fn command(env_var_processors: Option<Value>) -> Result<Command> {
        Command::with_handler(
            Self {
                env_var_processors: env_var_processors.unwrap_or_default(),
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

    /// `convertToFormat($config, $format)`.
    fn convert_to_format(config: &Value, format: &str) -> Result<String> {
        match format {
            "txt" | "yaml" => symfony_yaml::dump(config, 10, 4, symfony_yaml::Flags::default())
                .map(|s| s.to_string_lossy().into_owned())
                .map_err(|e| ConsoleError::Thrown(Thrown::new(e.class(), e.to_string(), 0))),
            "json" => Ok(json::encode(
                config,
                JSON_PRETTY_PRINT
                    | JSON_UNESCAPED_SLASHES
                    | JSON_UNESCAPED_UNICODE
                    | JSON_INVALID_UTF8_SUBSTITUTE,
                512,
            )
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default()),
            _ => Err(ConsoleError::InvalidArgument(format!(
                "Supported formats are \"{}\".",
                Self::get_available_format_options().join("\", \"")
            ))),
        }
    }

    /// `compileContainer()`: the kernel's container built again, and its
    /// compiler's passes run.
    fn compile_container(&self, kernel: &dyn KernelInterface) -> Result<SharedContainer> {
        // The kernel is not booted: PHP does this to a clone of the kernel.
        kernel
            .initialize_bundles()
            .ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "Error",
                    "Call to undefined method initializeBundles()",
                    0,
                ))
            })?
            .map_err(|e| di_error(&e))?;
        let container = kernel
            .build_container()
            .ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "ReflectionException",
                    "Method buildContainer() does not exist",
                    0,
                ))
            })?
            .map_err(|e| di_error(&e))?;
        {
            let mut builder = lock(&container);
            // `$container->set('container.env_var_processors_locator', $this->envVarProcessors)`
            if self.env_var_processors.is_truthy() {
                let resolver = LocatorEnvVarResolver::new(
                    self.env_var_processors.clone(),
                    builder.env_var_resolver(),
                );
                builder.set_env_var_resolver(Arc::new(resolver));
            }
            let passes = builder.get_compiler_pass_config().get_passes();
            let result = Compiler::run(&passes, &mut builder);
            builder
                .get_compiler()
                .get_service_reference_graph_mut()
                .clear();
            result.map_err(|e| di_error(&e))?;
        }

        Ok(container)
    }

    /// `getConfigForExtension($extension, $container)`.
    fn get_config_for_extension(
        extension: &dyn ExtensionInterface,
        container: &mut ContainerBuilder,
    ) -> Result<PhpArray> {
        let extension_alias = extension.get_alias();

        let mut extension_config = None;
        for pass in container.get_compiler_pass_config().get_passes() {
            if let Some(config) =
                pass.with(|pass: &mut ValidateEnvPlaceholdersPass| pass.get_extension_config())
            {
                extension_config = Some(config);
                break;
            }
        }

        if let Some(config) = extension_config
            .as_ref()
            .and_then(|c| c.get(&extension_alias))
        {
            return Ok(config.clone());
        }

        // Fall back to default config if the extension has one

        if !has_configuration(extension) {
            return Err(logic_exception(format!(
                "The extension with alias \"{extension_alias}\" does not have configuration."
            )));
        }

        let configs = container.get_extension_config(&extension_alias);
        let configuration =
            validate_configuration(extension, extension.get_configuration(&configs, container))?;

        Processor::new()
            .process_configuration(configuration.as_ref(), &PhpArray::list(configs))
            .map_err(|e| config_error(&e))
    }

    /// `getConfig($extension, $container, $resolveEnvs)`.
    fn get_config(
        extension: &dyn ExtensionInterface,
        container: &SharedContainer,
        resolve_envs: bool,
    ) -> Result<Value> {
        let mut container = lock(container);
        let config = Self::get_config_for_extension(extension, &mut container)?;
        let resolved = container
            .get_parameter_bag()
            .resolve_value(&Value::Array(config), &[])
            .map_err(|e| di_error(&e))?;
        let format = if resolve_envs {
            EnvFormat::Resolve
        } else {
            EnvFormat::Placeholder
        };
        let config = container
            .resolve_env_placeholders(resolved, &format, None)
            .map_err(|e| di_error(&e))?;
        Ok(if resolve_envs {
            unescape_value(&config)
        } else {
            config
        })
    }

    /// `getAvailableExtensions()`.
    fn get_available_extensions(&mut self, kernel: &dyn KernelInterface) -> Result<Vec<Value>> {
        let container = self.debug_container.get_container_builder(kernel)?;
        let extensions = lock(&container)
            .get_extensions()
            .keys()
            .map(Value::from)
            .collect();
        Ok(extensions)
    }

    /// `getAvailableBundles()`.
    fn get_available_bundles(kernel: &dyn KernelInterface) -> Vec<Value> {
        kernel
            .get_bundles()
            .into_iter()
            .map(|(_, bundle)| Value::from(bundle.get_name().as_str()))
            .collect()
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> Vec<&'static str> {
        vec!["txt", "yaml", "json"]
    }
}

/// `getConfigForPath($config, $path, $alias)`: the configuration at the
/// last step of `path`.
fn get_config_for_path(config: &Value, path: &str, alias: &str) -> Result<Value> {
    let steps: Vec<&str> = path.split('.').collect();
    resolve_path(config, &steps).cloned().ok_or_else(|| {
        ConsoleError::Logic(format!(
            "Unable to find configuration for \"{alias}.{path}\"."
        ))
    })
}

/// `resolvePath($config, $steps)`: resolves the steps of a path against the
/// configuration, joining consecutive steps when a key contains dots, for
/// example `options.option.main` for the `option.main` key.
fn resolve_path<'a>(config: &'a Value, steps: &[&str]) -> Option<&'a Value> {
    if steps.is_empty() {
        return Some(config);
    }
    let config = config.as_array()?;

    // shortest key first, so that a path made of single steps resolves without backtracking
    (1..=steps.len()).find_map(|i| {
        let next = config.get(&Key::from(steps[..i].join(".").as_str()))?;
        resolve_path(next, &steps[i..])
    })
}

/// `buildPathsCompletion($paths, $prefix)`.
fn build_paths_completion(paths: &PhpArray, prefix: &str, completion_paths: &mut Vec<String>) {
    for (key, values) in paths.iter() {
        let key = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        if let Value::Array(values) = values {
            build_paths_completion(values, &format!("{prefix}{key}."), completion_paths);
        } else {
            let path = format!("{prefix}{key}");
            // `$completionPaths += ...`: the first one is kept.
            if !completion_paths.contains(&path) {
                completion_paths.push(path);
            }
        }
    }
}

impl CommandHandler for ConfigDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:config",
            Some("Dump the current configuration for an extension"),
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
                "name",
                Some(OPTIONAL),
                "The bundle name or the extension alias",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputArgument::new(
                "path",
                Some(OPTIONAL),
                "The configuration option path",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "resolve-env",
                Shortcut::None,
                Some(VALUE_NONE),
                "Display resolved environment variable values instead of placeholders",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The output format (\"{}\")",
                    Self::get_available_format_options().join("\", \"")
                ),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command dumps the current configuration for an\n",
            "extension/bundle.\n",
            "\n",
            "Either the extension alias or bundle name can be used:\n",
            "\n",
            "  <info>%command.invocation% framework</info>\n",
            "  <info>%command.invocation% FrameworkBundle</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>%command.invocation% framework --format=json</info>\n",
            "\n",
            "For dumping a specific option, add its path as second argument:\n",
            "\n",
            "  <info>%command.invocation% framework serializer.enabled</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let kernel = self.kernel()?;
        let name = input.get_argument("name")?;
        let path = input.get_argument("path")?;
        let resolve_env = input.get_option("resolve-env")?.is_truthy();
        let format = text(&input.get_option("format")?);

        if name.is_null() {
            let mut error_io = SymfonyStyle::new(input, output)?.get_error_style()?;
            list_bundles(&mut error_io, kernel.as_ref())?;
            list_non_bundle_extensions(&mut error_io, kernel.as_ref(), &mut self.debug_container)?;

            let invocation = format_escaped(Invoked::Command(command), None);
            error_io.comment(&[&format!("Provide the name of a bundle as the first argument of this command to dump its configuration. (e.g. <comment>{invocation} FrameworkBundle</comment>)")])?;
            error_io.comment(&[&format!("For dumping a specific option, add its path as the second argument of this command. (e.g. <comment>{invocation} FrameworkBundle serializer</comment> to dump the <comment>framework.serializer</comment> configuration)")])?;

            return Ok(0);
        }
        let mut name = text(&name);

        let mut extension = find_extension(&name, kernel.as_ref(), &mut self.debug_container)?;
        let container = self.compile_container(kernel.as_ref())?;
        let mut path = (!path.is_null()).then(|| text(&path));

        let aliased = match &path {
            Some(path) => resolve_aliased_path(extension.as_ref(), path, &lock(&container))?,
            None => None,
        };
        if let Some((target, rest, alias_path)) = aliased {
            extension = target;
            path = rest;
            name = extension.get_alias();
            let io = SymfonyStyle::new(input, output)?;
            io.get_error_style()?.comment(&[&format!(
                "\"{alias_path}\" is an alias of the \"{name}\" configuration."
            )])?;
        }

        let extension_alias = extension.get_alias();

        let config = Self::get_config(extension.as_ref(), &container, resolve_env)?;

        let mut io = SymfonyStyle::new(input, output)?;
        let Some(path) = path else {
            if format == "txt" {
                io.title(&format!(
                    "Current configuration for {}",
                    OutputFormatter::escape(&if name == extension_alias {
                        format!("extension with alias \"{extension_alias}\"")
                    } else {
                        format!("\"{name}\"")
                    })
                ))?;

                let doc_url = get_doc_url(extension.as_ref(), &mut lock(&container))?;
                if let Some(doc_url) = doc_url {
                    io.comment(&[format!(
                        "Documentation at {}",
                        OutputFormatter::escape(&doc_url)
                    )
                    .as_str()])?;
                }
            }

            let mut dumped = PhpArray::new();
            dumped.insert(extension_alias.as_str(), config);
            io.writeln_all(
                &[Self::convert_to_format(&Value::Array(dumped), &format)?],
                OUTPUT_RAW,
            )?;

            return Ok(0);
        };

        let config = match get_config_for_path(&config, &path, &extension_alias) {
            Ok(config) => config,
            Err(ConsoleError::Logic(message)) => {
                let mut error_io = io.get_error_style()?;
                error_io.error(&[message.as_str()])?;

                return Ok(1);
            }
            Err(e) => return Err(e),
        };

        if format == "txt" {
            io.title(&format!(
                "Current configuration for \"{}.{}\"",
                OutputFormatter::escape(&extension_alias),
                OutputFormatter::escape(&path)
            ))?;
        }

        io.writeln_all(&[Self::convert_to_format(&config, &format)?], OUTPUT_RAW)?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            let kernel = self.kernel()?;
            suggestions.suggest_values(&self.get_available_extensions(kernel.as_ref())?);
            suggestions.suggest_values(&Self::get_available_bundles(kernel.as_ref()));

            return Ok(());
        }

        if input.must_suggest_argument_values_for("path") {
            let name = input.input().get_argument("name")?;
            if !name.is_null() {
                let kernel = self.kernel()?;
                let config =
                    find_extension(&text(&name), kernel.as_ref(), &mut self.debug_container)
                        .and_then(|extension| {
                            let container = self.compile_container(kernel.as_ref())?;
                            Self::get_config(extension.as_ref(), &container, false)
                        });
                match config {
                    Ok(config) => {
                        let mut paths = Vec::new();
                        if let Value::Array(config) = &config {
                            build_paths_completion(config, "", &mut paths);
                        }
                        let paths: Vec<Value> =
                            paths.iter().map(|p| Value::from(p.as_str())).collect();
                        suggestions.suggest_values(&paths);
                    }
                    Err(ConsoleError::Logic(_)) => {}
                    Err(e) => return Err(e),
                }
            }
        }

        if input.must_suggest_option_values_for("format") {
            let formats: Vec<Value> = Self::get_available_format_options()
                .into_iter()
                .map(Value::from)
                .collect();
            suggestions.suggest_values(&formats);
        }
        Ok(())
    }
}

/// The constructor of `ConfigDebugCommand` for a container's class
/// registry: `new ConfigDebugCommand($envVarProcessors)`, the command as
/// a PHP object. The metadata the registry already has (recorded from
/// PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let env_var_processors = argument(arguments, 0, "envVarProcessors");
            let command = ConfigDebugCommand::command(env_var_processors)
                .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
