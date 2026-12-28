//! Port of Symfony\Bundle\FrameworkBundle\Command\YamlLintCommand.php:
//! `lint:yaml` of the Yaml component, which also finds the files of a
//! bundle (`@AcmeDemoBundle`): a path that is not a directory is located
//! by the application's kernel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/YamlLintCommand.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::bundle_support::service::{self, Service};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_yaml::Environment;
use symfony_yaml::command::lint_command::LintCommand as BaseLintCommand;
use symfony_yaml::schema::{FileHeaderSchemaResolver, SchemaValidator, SchemaValidatorInterface};

use super::yaml_lint_schema_resolver::{self, SharedSchemaResolver, YamlLintSchemaResolver};
use super::{application_kernel, di_error};

/// The class name.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintCommand";

/// A schema validator that a container's services share.
pub type SharedSchemaValidator = Arc<dyn SchemaValidatorInterface + Send + Sync>;

/// The help text `configure()` appends to the parent's.
const BUNDLE_HELP: &str = "
Or find all files in a bundle:

  <info>%command.invocation% @AcmeDemoBundle</info>
";

/// `class YamlLintCommand extends BaseLintCommand`.
pub struct YamlLintCommand {
    parent: BaseLintCommand,
    application: Arc<Mutex<Option<ApplicationHandle>>>,
}

impl YamlLintCommand {
    /// `new YamlLintCommand($schemaResolver, $schemaValidator, $projectDir)`.
    pub fn command(
        schema_resolver: Option<SharedSchemaResolver>,
        schema_validator: Option<SharedSchemaValidator>,
        project_dir: Option<&str>,
    ) -> Result<Command> {
        let application: Arc<Mutex<Option<ApplicationHandle>>> = Arc::new(Mutex::new(None));

        let provider_application = Arc::clone(&application);
        let directory_iterator_provider =
            move |directory: &PhpString,
                  default: &symfony_yaml::command::lint_command::DirectoryWalk| {
                let mut directory = directory.clone();
                if !to_path(directory.as_bytes()).is_some_and(|path| path.is_dir()) {
                    let application = provider_application
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    let kernel = application_kernel(application.as_ref())?;
                    directory = kernel
                        .locate_resource(&directory.to_string_lossy())
                        .map_err(|e| di_error(&e))?
                        .into();
                }

                default(&directory)
            };

        let is_readable_provider =
            |file_or_directory: &PhpString, default: &dyn Fn(&PhpString) -> bool| {
                file_or_directory.as_bytes().starts_with(b"@") || default(file_or_directory)
            };

        let mut parent = BaseLintCommand::new(
            Arc::new(Environment::new()),
            Some(Box::new(directory_iterator_provider)),
            Some(Box::new(is_readable_provider)),
        );
        if let Some(schema_resolver) = schema_resolver {
            parent = parent.with_schema_resolver(schema_resolver);
        }
        if let Some(schema_validator) = schema_validator {
            parent = parent.with_schema_validator(schema_validator);
        }
        if let Some(project_dir) = project_dir {
            parent = parent.with_base_dir(project_dir);
        }

        Command::with_handler(
            Self {
                parent,
                application,
            },
            None,
        )
    }
}

impl CommandHandler for YamlLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:yaml",
            Some("Lint a YAML file and outputs encountered errors"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.parent.configure(command)?;

        let help = format!("{}{BUNDLE_HELP}", command.get_help());
        command.set_help(&help);
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        *self
            .application
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = application.cloned();
        self.parent.set_application(application);
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        self.parent.execute(command, input, output)
    }

    fn complete(
        &mut self,
        command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        self.parent.complete(command, input, suggestions)
    }
}

/// `SchemaResolverInterface::class`.
const SCHEMA_RESOLVER_INTERFACE: &str = "Symfony\\Component\\Yaml\\Schema\\SchemaResolverInterface";
/// `SchemaValidatorInterface::class`.
const SCHEMA_VALIDATOR_INTERFACE: &str =
    "Symfony\\Component\\Yaml\\Schema\\SchemaValidatorInterface";
/// `FileHeaderSchemaResolver::class`.
const FILE_HEADER_SCHEMA_RESOLVER: &str =
    "Symfony\\Component\\Yaml\\Schema\\FileHeaderSchemaResolver";
/// `SchemaValidator::class`.
const SCHEMA_VALIDATOR: &str = "Symfony\\Component\\Yaml\\Schema\\SchemaValidator";

/// A schema resolver as the object of the class `class`.
pub fn schema_resolver_value(class: &str, resolver: SharedSchemaResolver) -> Value {
    Service::new(class, resolver)
        .implementing(&[SCHEMA_RESOLVER_INTERFACE])
        .into_value()
}

/// A schema validator as the object of the class `class`.
pub fn schema_validator_value(class: &str, validator: SharedSchemaValidator) -> Value {
    Service::new(class, validator)
        .implementing(&[SCHEMA_VALIDATOR_INTERFACE])
        .into_value()
}

/// The object of type `ty` that a constructor argument holds, if it is
/// not `null`.
fn optional_service<T: Clone + Send + Sync + 'static>(
    arguments: &PhpArray,
    class: &str,
    (position, name): (i64, &str),
    ty: &str,
) -> DiResult<Option<T>> {
    let value = service::argument(arguments, position, name);
    if value.is_null() {
        return Ok(None);
    }
    Service::<T>::of(&value)
        .cloned()
        .map(Some)
        .ok_or_else(|| service::type_error(class, position, name, &format!("?{ty}"), &value))
}

/// The constructors of the command and of the schema classes for a
/// container's class registry.
pub fn register_classes(registry: &mut ClassRegistry) {
    super::add_command(registry, CLASS, |arguments| {
        let resolver = optional_service(
            arguments,
            CLASS,
            (0, "schemaResolver"),
            SCHEMA_RESOLVER_INTERFACE,
        )
        .map_err(|e| di_error(&e))?;
        let validator = optional_service(
            arguments,
            CLASS,
            (1, "schemaValidator"),
            SCHEMA_VALIDATOR_INTERFACE,
        )
        .map_err(|e| di_error(&e))?;
        let project_dir = service::string_argument(arguments, 2, "projectDir");
        YamlLintCommand::command(resolver, validator, project_dir.as_deref())
    });
    service::add_class(
        registry,
        FILE_HEADER_SCHEMA_RESOLVER,
        &[SCHEMA_RESOLVER_INTERFACE],
        |_| {
            Ok(schema_resolver_value(
                FILE_HEADER_SCHEMA_RESOLVER,
                Arc::new(FileHeaderSchemaResolver),
            ))
        },
    );
    service::add_class(
        registry,
        SCHEMA_VALIDATOR,
        &[SCHEMA_VALIDATOR_INTERFACE],
        |_| {
            Ok(schema_validator_value(
                SCHEMA_VALIDATOR,
                Arc::new(SchemaValidator::new()),
            ))
        },
    );
    service::add_class(
        registry,
        yaml_lint_schema_resolver::CLASS,
        &[SCHEMA_RESOLVER_INTERFACE],
        |arguments| {
            let config_dir = service::string_argument(arguments, 0, "configDir");
            let resolver = optional_service(
                arguments,
                yaml_lint_schema_resolver::CLASS,
                (1, "schemaResolver"),
                SCHEMA_RESOLVER_INTERFACE,
            )?;
            Ok(schema_resolver_value(
                yaml_lint_schema_resolver::CLASS,
                Arc::new(YamlLintSchemaResolver::new(config_dir.as_deref(), resolver)),
            ))
        },
    );
}
