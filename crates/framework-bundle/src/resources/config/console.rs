//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\console.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/console.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.suggest_missing_package_subscriber"),
            Some(
                "Symfony\\Bundle\\FrameworkBundle\\EventListener\\SuggestMissingPackageSubscriber",
            ),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some(".console.validate_question_input_listener"),
            Some("Symfony\\Component\\Console\\EventListener\\ValidateQuestionInputListener"),
        )?
        .args(php_array![service("validator")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("console.command.about"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\AboutCommand"),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.assets_install"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\AssetsInstallCommand"),
        )?
        .args(php_array![
            service("filesystem"),
            param("kernel.project_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_clear"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CacheClearCommand"),
        )?
        .args(php_array![service("cache_clearer"), service("filesystem")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_clear"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolClearCommand"),
        )?
        .args(php_array![service("cache.global_clearer")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_prune"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolPruneCommand"),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_invalidate_tags"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolInvalidateTagsCommand"),
        )?
        .args(php_array![tagged_locator(
            "cache.taggable",
            Some("pool"),
            PhpArray::new(),
            true
        ),])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_delete"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolDeleteCommand"),
        )?
        .args(php_array![service("cache.global_clearer")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_list"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolListCommand"),
        )?
        .args(php_array![Value::Null])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_warmup"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\CacheWarmupCommand"),
        )?
        .args(php_array![service("cache_warmer")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.config_debug"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\ConfigDebugCommand"),
        )?
        .args(php_array![service("container.env_var_processors_locator")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.config_dump_reference"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\ConfigDumpReferenceCommand"),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.container_debug"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\ContainerDebugCommand"),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.container_lint"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\ContainerLintCommand"),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.debug_autowiring"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\DebugAutowiringCommand"),
        )?
        .args(php_array![
            Value::Null,
            service("debug.file_link_formatter").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.event_dispatcher_debug"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\EventDispatcherDebugCommand"),
        )?
        .args(php_array![tagged_locator(
            "event_dispatcher.dispatcher",
            Some("name"),
            PhpArray::new(),
            true
        ),])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_consume_messages"),
            Some("Symfony\\Component\\Messenger\\Command\\ConsumeMessagesCommand"),
        )?
        .args(php_array![
            abstract_arg("Routable message bus"),
            service("messenger.receiver_locator"),
            service("event_dispatcher"),
            service("logger").null_on_invalid(),
            PhpArray::new(), // Receiver names
            service("messenger.listener.reset_services").null_on_invalid(),
            PhpArray::new(), // Bus names
            service("messenger.rate_limiter_locator").null_on_invalid(),
            Value::Null,
        ])?
        .tag("console.command", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("console.command.messenger_setup_transports"),
            Some("Symfony\\Component\\Messenger\\Command\\SetupTransportsCommand"),
        )?
        .args(php_array![
            service("messenger.receiver_locator"),
            PhpArray::new(), // Receiver names
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_debug"),
            Some("Symfony\\Component\\Messenger\\Command\\DebugCommand"),
        )?
        .args(php_array![
            PhpArray::new(), // Message to handlers mapping
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_stop_workers"),
            Some("Symfony\\Component\\Messenger\\Command\\StopWorkersCommand"),
        )?
        .args(php_array![service(
            "cache.messenger.restart_workers_signal"
        )])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_failed_messages_retry"),
            Some("Symfony\\Component\\Messenger\\Command\\FailedMessagesRetryCommand"),
        )?
        .args(php_array![
            abstract_arg("Default failure receiver name"),
            abstract_arg("Receivers"),
            service("messenger.routable_message_bus"),
            service("event_dispatcher"),
            service("logger").null_on_invalid(),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
            Value::Null,
        ])?
        .tag("console.command", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("console.command.messenger_failed_messages_show"),
            Some("Symfony\\Component\\Messenger\\Command\\FailedMessagesShowCommand"),
        )?
        .args(php_array![
            abstract_arg("Default failure receiver name"),
            abstract_arg("Receivers"),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_failed_messages_remove"),
            Some("Symfony\\Component\\Messenger\\Command\\FailedMessagesRemoveCommand"),
        )?
        .args(php_array![
            abstract_arg("Default failure receiver name"),
            abstract_arg("Receivers"),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_stats"),
            Some("Symfony\\Component\\Messenger\\Command\\StatsCommand"),
        )?
        .args(php_array![
            service("messenger.receiver_locator"),
            abstract_arg("Receivers names"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.scheduler_debug"),
            Some("Symfony\\Component\\Scheduler\\Command\\DebugCommand"),
        )?
        .args(php_array![tagged_locator(
            "scheduler.schedule_provider",
            Some("name"),
            PhpArray::new(),
            true
        ),])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.router_debug"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\RouterDebugCommand"),
        )?
        .args(php_array![
            service("router"),
            service("debug.file_link_formatter").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.router_match"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\RouterMatchCommand"),
        )?
        .args(php_array![
            service("router"),
            tagged_iterator(
                "routing.expression_language_provider",
                None,
                PhpArray::new(),
                true
            ),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.serializer_debug"),
            Some("Symfony\\Component\\Serializer\\Command\\DebugCommand"),
        )?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        ),])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_debug"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\TranslationDebugCommand"),
        )?
        .args(php_array![
            service("translator"),
            service("translation.reader"),
            service("translation.extractor"),
            param("translator.default_path"),
            Value::Null,     // twig.default_path
            PhpArray::new(), // Translator paths
            PhpArray::new(), // Twig paths
            param("kernel.enabled_locales"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_extract"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\TranslationExtractCommand"),
        )?
        .args(php_array![
            service("translation.writer"),
            service("translation.reader"),
            service("translation.extractor"),
            param("kernel.default_locale"),
            param("translator.default_path"),
            Value::Null,     // twig.default_path
            PhpArray::new(), // Translator paths
            PhpArray::new(), // Twig paths
            param("kernel.enabled_locales"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.validator_debug"),
            Some("Symfony\\Component\\Validator\\Command\\DebugCommand"),
        )?
        .args(php_array![service("validator")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_pull"),
            Some("Symfony\\Component\\Translation\\Command\\TranslationPullCommand"),
        )?
        .args(php_array![
            service("translation.provider_collection"),
            service("translation.writer"),
            service("translation.reader"),
            param("kernel.default_locale"),
            PhpArray::new(), // Translator paths
            PhpArray::new(), // Enabled locales
        ])?
        .tag(
            "console.command",
            php_array!["command" => "translation:pull"],
        )?;
    services
        .set(
            Some("console.command.translation_push"),
            Some("Symfony\\Component\\Translation\\Command\\TranslationPushCommand"),
        )?
        .args(php_array![
            service("translation.provider_collection"),
            service("translation.reader"),
            PhpArray::new(), // Translator paths
            PhpArray::new(), // Enabled locales
        ])?
        .tag(
            "console.command",
            php_array!["command" => "translation:push"],
        )?;
    services
        .set(
            Some("console.command.workflow_dump"),
            Some("Symfony\\Component\\Workflow\\Command\\WorkflowDumpCommand"),
        )?
        .args(php_array![
            tagged_locator("workflow", Some("name"), PhpArray::new(), true),
            service("event_dispatcher").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.xliff_lint"),
            Some("Symfony\\Component\\Translation\\Command\\XliffLintCommand"),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.yaml_lint"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintCommand"),
        )?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_lint"),
            Some("Symfony\\Component\\Translation\\Command\\TranslationLintCommand"),
        )?
        .args(php_array![
            service("translator"),
            param("kernel.enabled_locales"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.form_debug"),
            Some("Symfony\\Component\\Form\\Command\\DebugCommand"),
        )?
        .args(php_array![
            service("form.registry"),
            PhpArray::new(), // All form types namespaces are stored here by FormPass
            PhpArray::new(), // All services form types are stored here by FormPass
            PhpArray::new(), // All type extensions are stored here by FormPass
            PhpArray::new(), // All type guessers are stored here by FormPass
            service("debug.file_link_formatter").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_set"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsSetCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_remove"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsRemoveCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_generate_key"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsGenerateKeysCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_list"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsListCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_reveal"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsRevealCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_decrypt_to_local"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsDecryptToLocalCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.secrets_encrypt_from_local"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsEncryptFromLocalCommand"),
        )?
        .args(php_array![
            service("secrets.vault"),
            service("secrets.local_vault").ignore_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.error_dumper"),
            Some("Symfony\\Component\\ErrorHandler\\Command\\ErrorDumpCommand"),
        )?
        .args(php_array![
            service("filesystem"),
            service("error_renderer.html"),
            service("Symfony\\WebpackEncoreBundle\\Asset\\EntrypointLookupInterface")
                .null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.messenger.application"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Console\\Application"),
        )?
        .share(false)?
        .call("setAutoExit", php_array![false], false)?
        .args(php_array![service("kernel")])?;
    services
        .set(
            Some("console.messenger.execute_command_handler"),
            Some("Symfony\\Component\\Console\\Messenger\\RunCommandMessageHandler"),
        )?
        .args(php_array![service("console.messenger.application")])?
        .tag("messenger.message_handler", php_array!["sign" => true])?;

    Ok(())
}
