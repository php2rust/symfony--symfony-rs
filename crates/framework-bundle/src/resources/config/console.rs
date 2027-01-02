//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_locator,
};

const ABOUT_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\AboutCommand";
const APPLICATION: &str = "Symfony\\Bundle\\FrameworkBundle\\Console\\Application";
const ASSETS_INSTALL_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\AssetsInstallCommand";
const CACHE_CLEAR_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\CacheClearCommand";
const CACHE_WARMUP_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\CacheWarmupCommand";
const COMMAND_DEBUG_COMMAND: &str = "Symfony\\Component\\Validator\\Command\\DebugCommand";
const CONFIG_DEBUG_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\ConfigDebugCommand";
const CONFIG_DUMP_REFERENCE_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\ConfigDumpReferenceCommand";
const CONSOLE_LOCALE_LISTENER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\EventListener\\ConsoleLocaleListener";
const CONTAINER_DEBUG_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\ContainerDebugCommand";
const CONTAINER_LINT_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\ContainerLintCommand";
const DEBUG_AUTOCONFIGURATION_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\DebugAutoconfigurationCommand";
const DEBUG_AUTOWIRING_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\DebugAutowiringCommand";
const DEBUG_COMMAND: &str = "Symfony\\Component\\Serializer\\Command\\DebugCommand";
const ENTRYPOINT_LOOKUP_INTERFACE: &str =
    "Symfony\\WebpackEncoreBundle\\Asset\\EntrypointLookupInterface";
const ERROR_DUMP_COMMAND: &str = "Symfony\\Component\\ErrorHandler\\Command\\ErrorDumpCommand";
const EVENT_DISPATCHER_DEBUG_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\EventDispatcherDebugCommand";
const EXPRESSION_LINT_COMMAND: &str =
    "Symfony\\Component\\HttpKernel\\Command\\ExpressionLintCommand";
const FILE_HEADER_SCHEMA_RESOLVER: &str =
    "Symfony\\Component\\Yaml\\Schema\\FileHeaderSchemaResolver";
const FORM_COMMAND_DEBUG_COMMAND: &str = "Symfony\\Component\\Form\\Command\\DebugCommand";
const ROUTER_DEBUG_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\RouterDebugCommand";
const RUN_COMMAND_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\Console\\Messenger\\RunCommandMessageHandler";
const SCHEMA_VALIDATOR: &str = "Symfony\\Component\\Yaml\\Schema\\SchemaValidator";
const SECRETS_DECRYPT_TO_LOCAL_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsDecryptToLocalCommand";
const SECRETS_ENCRYPT_FROM_LOCAL_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsEncryptFromLocalCommand";
const SECRETS_GENERATE_KEYS_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsGenerateKeysCommand";
const SECRETS_LIST_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsListCommand";
const SECRETS_REMOVE_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsRemoveCommand";
const SECRETS_REVEAL_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsRevealCommand";
const SECRETS_SET_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsSetCommand";
const SUGGEST_MISSING_PACKAGE_SUBSCRIBER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\EventListener\\SuggestMissingPackageSubscriber";
const VALIDATE_QUESTION_INPUT_LISTENER: &str =
    "Symfony\\Component\\Console\\EventListener\\ValidateQuestionInputListener";
const XLIFF_LINT_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\XliffLintCommand";
const YAML_LINT_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintCommand";
const YAML_LINT_SCHEMA_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintSchemaResolver";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.suggest_missing_package_subscriber"),
            Some(SUGGEST_MISSING_PACKAGE_SUBSCRIBER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some(".console.validate_question_input_listener"),
            Some(VALIDATE_QUESTION_INPUT_LISTENER),
        )?
        .args(php_array![service("validator")])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "validator"],
        )?;
    services
        .set(
            Some(".console.locale_listener"),
            Some(CONSOLE_LOCALE_LISTENER),
        )?
        .args(php_array![
            param("kernel.default_locale"),
            service("request_stack")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("console.command.about"), Some(ABOUT_COMMAND))?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.assets_install"),
            Some(ASSETS_INSTALL_COMMAND),
        )?
        .args(php_array![
            service("filesystem"),
            param("kernel.project_dir")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_clear"),
            Some(CACHE_CLEAR_COMMAND),
        )?
        .args(php_array![service("cache_clearer"), service("filesystem")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_warmup"),
            Some(CACHE_WARMUP_COMMAND),
        )?
        .args(php_array![service("cache_warmer")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.config_debug"),
            Some(CONFIG_DEBUG_COMMAND),
        )?
        .args(php_array![service("container.env_var_processors_locator")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.config_dump_reference"),
            Some(CONFIG_DUMP_REFERENCE_COMMAND),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.container_debug"),
            Some(CONTAINER_DEBUG_COMMAND),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.container_lint"),
            Some(CONTAINER_LINT_COMMAND),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.expression_lint"),
            Some(EXPRESSION_LINT_COMMAND),
        )?
        .args(php_array![
            abstract_arg("expression languages, set in RegisterCompiledExpressionLanguagesPass"),
            service("expression_language.collector")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.debug_autoconfiguration"),
            Some(DEBUG_AUTOCONFIGURATION_COMMAND),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.debug_autowiring"),
            Some(DEBUG_AUTOWIRING_COMMAND),
        )?
        .args(php_array![
            Value::Null,
            service("debug.file_link_formatter").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.event_dispatcher_debug"),
            Some(EVENT_DISPATCHER_DEBUG_COMMAND),
        )?
        .args(php_array![tagged_locator(
            "event_dispatcher.dispatcher",
            Some("name"),
            PhpArray::new(),
            true
        )])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.router_debug"),
            Some(ROUTER_DEBUG_COMMAND),
        )?
        .args(php_array![
            service("router"),
            service("debug.file_link_formatter").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "router"],
        )?;
    services
        .set(
            Some("console.command.serializer_debug"),
            Some(DEBUG_COMMAND),
        )?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        )])?
        .tag("console.command", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "serializer"],
        )?;
    services
        .set(
            Some("console.command.validator_debug"),
            Some(COMMAND_DEBUG_COMMAND),
        )?
        .args(php_array![service("validator")])?
        .tag("console.command", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "validator"],
        )?;
    services
        .set(Some("console.command.xliff_lint"), Some(XLIFF_LINT_COMMAND))?
        .tag("console.command", PhpArray::new())?;
    services
        .set(Some("console.command.yaml_lint"), Some(YAML_LINT_COMMAND))?
        .args(php_array![
            inline_service(Some(YAML_LINT_SCHEMA_RESOLVER)).args(php_array![
                Value::Null,
                inline_service(Some(FILE_HEADER_SCHEMA_RESOLVER))
            ])?,
            inline_service(Some(SCHEMA_VALIDATOR)),
            param("kernel.project_dir")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.form_debug"),
            Some(FORM_COMMAND_DEBUG_COMMAND),
        )?
        .args(php_array![
            service("form.registry"),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            service("debug.file_link_formatter").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_set"),
            Some(SECRETS_SET_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_remove"),
            Some(SECRETS_REMOVE_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_generate_key"),
            Some(SECRETS_GENERATE_KEYS_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_list"),
            Some(SECRETS_LIST_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_reveal"),
            Some(SECRETS_REVEAL_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_decrypt_to_local"),
            Some(SECRETS_DECRYPT_TO_LOCAL_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_encrypt_from_local"),
            Some(SECRETS_ENCRYPT_FROM_LOCAL_COMMAND),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.error_dumper"),
            Some(ERROR_DUMP_COMMAND),
        )?
        .args(php_array![
            service("filesystem"),
            service("error_renderer.html"),
            service(ENTRYPOINT_LOOKUP_INTERFACE).null_on_invalid(),
            service("services_resetter")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(Some("console.messenger.application"), Some(APPLICATION))?
        .share(false)?
        .call("setAutoExit", php_array![false], false)?
        .args(php_array![service("kernel")])?;
    services
        .set(
            Some("console.messenger.execute_command_handler"),
            Some(RUN_COMMAND_MESSAGE_HANDLER),
        )?
        .args(php_array![service("console.messenger.application")])?
        .tag("messenger.message_handler", php_array!["sign" => true])?;

    Ok(())
}
