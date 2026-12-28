//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

const CONSUME_MESSAGES_COMMAND: &str =
    "Symfony\\Component\\Messenger\\Command\\ConsumeMessagesCommand";
const DEBUG_COMMAND: &str = "Symfony\\Component\\Messenger\\Command\\DebugCommand";
const FAILED_MESSAGES_REMOVE_COMMAND: &str =
    "Symfony\\Component\\Messenger\\Command\\FailedMessagesRemoveCommand";
const FAILED_MESSAGES_RETRY_COMMAND: &str =
    "Symfony\\Component\\Messenger\\Command\\FailedMessagesRetryCommand";
const FAILED_MESSAGES_SHOW_COMMAND: &str =
    "Symfony\\Component\\Messenger\\Command\\FailedMessagesShowCommand";
const SETUP_TRANSPORTS_COMMAND: &str =
    "Symfony\\Component\\Messenger\\Command\\SetupTransportsCommand";
const SHOW_MESSAGES_COMMAND: &str = "Symfony\\Component\\Messenger\\Command\\ShowMessagesCommand";
const STATS_COMMAND: &str = "Symfony\\Component\\Messenger\\Command\\StatsCommand";
const STOP_WORKERS_COMMAND: &str = "Symfony\\Component\\Messenger\\Command\\StopWorkersCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.command.messenger_consume_messages"),
            Some(CONSUME_MESSAGES_COMMAND),
        )?
        .args(php_array![
            abstract_arg("Routable message bus"),
            service("messenger.receiver_locator"),
            service("event_dispatcher"),
            service("logger").null_on_invalid(),
            PhpArray::new(),
            service("messenger.listener.reset_services").null_on_invalid(),
            PhpArray::new(),
            service("messenger.rate_limiter_locator").null_on_invalid(),
            Value::Null,
            "%kernel.project_dir%/bin/console",
            service("messenger.cooldown_strategy_locator")
        ])?
        .tag("console.command", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("console.command.messenger_setup_transports"),
            Some(SETUP_TRANSPORTS_COMMAND),
        )?
        .args(php_array![
            service("messenger.receiver_locator"),
            PhpArray::new()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(Some("console.command.messenger_debug"), Some(DEBUG_COMMAND))?
        .args(php_array![PhpArray::new()])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_stop_workers"),
            Some(STOP_WORKERS_COMMAND),
        )?
        .args(php_array![service(
            "cache.messenger.restart_workers_signal"
        )])?
        .tag("console.command", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.messenger.restart_workers_signal"],
        )?;
    services
        .set(
            Some("console.command.messenger_failed_messages_retry"),
            Some(FAILED_MESSAGES_RETRY_COMMAND),
        )?
        .args(php_array![
            abstract_arg("Default failure receiver name"),
            abstract_arg("Receivers"),
            service("messenger.routable_message_bus"),
            service("event_dispatcher"),
            service("logger").null_on_invalid(),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
            Value::Null,
            service("clock")
        ])?
        .tag("console.command", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("console.command.messenger_failed_messages_show"),
            Some(FAILED_MESSAGES_SHOW_COMMAND),
        )?
        .args(php_array![
            abstract_arg("Default failure receiver name"),
            abstract_arg("Receivers"),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
            service("clock")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_failed_messages_remove"),
            Some(FAILED_MESSAGES_REMOVE_COMMAND),
        )?
        .args(php_array![
            abstract_arg("Default failure receiver name"),
            abstract_arg("Receivers"),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
            service("clock")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(Some("console.command.messenger_stats"), Some(STATS_COMMAND))?
        .args(php_array![
            service("messenger.receiver_locator"),
            abstract_arg("Receivers names")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.messenger_show"),
            Some(SHOW_MESSAGES_COMMAND),
        )?
        .args(php_array![
            service("messenger.receiver_locator"),
            abstract_arg("Receivers names"),
            service(".messenger.transport.native_php_serializer").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
