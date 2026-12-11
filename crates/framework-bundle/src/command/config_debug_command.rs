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

use php_value::array::Key;
use php_value::json::{self, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE};
use php_value::value::Thrown;
use php_value::{PhpArray, Value};
use symfony_config::definition::Processor;
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Compiler, ValidateEnvPlaceholdersPass};
use symfony_dependency_injection::container_builder::{
    ContainerBuilder, EnvFormat, LocatorEnvVarResolver,
};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_http_kernel::kernel::KernelInterface;

use super::abstract_config_command::{
    find_extension, has_configuration, list_bundles, list_non_bundle_extensions, logic_exception,
    validate_configuration,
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

/// A symfony-config error as PHP's exception.
fn config_error(error: &symfony_config::Error) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        error.class().name(),
        String::from_utf8_lossy(error.get_message()).into_owned(),
        0,
    ))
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
                JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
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
        // `clone $kernel` then `boot()`: the clone's bundles are new.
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
            .process_configuration(
                configuration.as_ref(),
                &PhpArray::list(configs.into_iter().map(Value::Array)),
            )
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
        container
            .resolve_env_placeholders(resolved, &format, None)
            .map_err(|e| di_error(&e))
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

    /// `getDocUrl($extension, $container)`.
    fn get_doc_url(
        extension: &dyn ExtensionInterface,
        container: &mut ContainerBuilder,
    ) -> Result<Option<String>> {
        let configs = container.get_extension_config(&extension.get_alias());
        let Some(configuration) = extension.get_configuration(&configs, container) else {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Error",
                "Call to a member function getConfigTreeBuilder() on null",
                0,
            )));
        };
        let node = configuration
            .get_config_tree_builder()
            .and_then(|tree_builder| tree_builder.get_root_node().get_node(true))
            .map_err(|e| config_error(&e))?;
        let url = node.get_attribute(b"docUrl", Value::Null);
        Ok((!url.is_null())
            .then(|| text(&url))
            .filter(|url| !url.is_empty()))
    }
}

/// `getConfigForPath($config, $path, $alias)`.
fn get_config_for_path(config: &Value, path: &str, alias: &str) -> Result<Value> {
    let mut config = config.clone();

    for step in path.split('.') {
        let next = config
            .as_array()
            .and_then(|array| array.get(&Key::from_value(&Value::from(step))?).cloned());
        let Some(next) = next else {
            return Err(ConsoleError::Logic(format!(
                "Unable to find configuration for \"{alias}.{path}\"."
            )));
        };

        config = next;
    }

    Ok(config)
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
            "  <info>php %command.full_name% framework</info>\n",
            "  <info>php %command.full_name% FrameworkBundle</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>php %command.full_name% framework --format=json</info>\n",
            "\n",
            "For dumping a specific option, add its path as second argument:\n",
            "\n",
            "  <info>php %command.full_name% framework serializer.enabled</info>\n",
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
        let name = input.get_argument("name")?;
        let path = input.get_argument("path")?;
        let resolve_env = input.get_option("resolve-env")?.is_truthy();
        let format = text(&input.get_option("format")?);
        let io = SymfonyStyle::new(input, output)?;

        if name.is_null() {
            let mut error_io = io.get_error_style()?;
            list_bundles(&mut error_io, kernel.as_ref())?;
            list_non_bundle_extensions(&mut error_io, kernel.as_ref(), &mut self.debug_container)?;

            error_io.comment(&["Provide the name of a bundle as the first argument of this command to dump its configuration. (e.g. <comment>debug:config FrameworkBundle</comment>)"])?;
            error_io.comment(&["For dumping a specific option, add its path as the second argument of this command. (e.g. <comment>debug:config FrameworkBundle serializer</comment> to dump the <comment>framework.serializer</comment> configuration)"])?;

            return Ok(0);
        }
        let name = text(&name);

        let extension = find_extension(&name, kernel.as_ref(), &mut self.debug_container)?;
        let extension_alias = extension.get_alias();
        let container = self.compile_container(kernel.as_ref())?;

        let config = Self::get_config(extension.as_ref(), &container, resolve_env)?;

        let mut io = io;
        if path.is_null() {
            if format == "txt" {
                io.title(&format!(
                    "Current configuration for {}",
                    if name == extension_alias {
                        format!("extension with alias \"{extension_alias}\"")
                    } else {
                        format!("\"{name}\"")
                    }
                ))?;

                let doc_url = Self::get_doc_url(extension.as_ref(), &mut lock(&container))?;
                if let Some(doc_url) = doc_url {
                    io.comment(&[format!("Documentation at {doc_url}").as_str()])?;
                }
            }

            let mut dumped = PhpArray::new();
            dumped.insert(extension_alias.as_str(), config);
            io.writeln_all(
                &[Self::convert_to_format(&Value::Array(dumped), &format)?],
                0,
            )?;

            return Ok(0);
        }
        let path = text(&path);

        let config = match get_config_for_path(&config, &path, &extension_alias) {
            Ok(config) => config,
            Err(ConsoleError::Logic(message)) => {
                let mut error_io = io.get_error_style()?;
                error_io.error(&[message.as_str()])?;

                return Ok(1);
            }
            Err(e) => return Err(e),
        };

        io.title(&format!(
            "Current configuration for \"{extension_alias}.{path}\""
        ))?;

        io.writeln_all(&[Self::convert_to_format(&config, &format)?], 0)?;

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
