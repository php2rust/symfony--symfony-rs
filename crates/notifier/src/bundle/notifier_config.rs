//! The service definitions of `Resources/config/notifier.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Resources/config/notifier.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator, tagged_locator,
};

const ADMIN_RECIPIENTS_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\AdminRecipientsProviderInterface";
const BROWSER_CHANNEL: &str = "Symfony\\Component\\Notifier\\Channel\\BrowserChannel";
const CHANNEL_POLICY: &str = "Symfony\\Component\\Notifier\\Channel\\ChannelPolicy";
const CHATTER: &str = "Symfony\\Component\\Notifier\\Chatter";
const CHATTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\ChatterInterface";
const CHAT_CHANNEL: &str = "Symfony\\Component\\Notifier\\Channel\\ChatChannel";
const CHAT_MESSAGE: &str = "Symfony\\Component\\Notifier\\Message\\ChatMessage";
const DEFAULT_FLASH_MESSAGE_IMPORTANCE_MAPPER: &str =
    "Symfony\\Component\\Notifier\\FlashMessage\\DefaultFlashMessageImportanceMapper";
const DESKTOP_CHANNEL: &str = "Symfony\\Component\\Notifier\\Channel\\DesktopChannel";
const DESKTOP_MESSAGE: &str = "Symfony\\Component\\Notifier\\Message\\DesktopMessage";
const EMAIL_CHANNEL: &str = "Symfony\\Component\\Notifier\\Channel\\EmailChannel";
const MESSAGE_HANDLER: &str = "Symfony\\Component\\Notifier\\Messenger\\MessageHandler";
const NOTIFICATION_LOGGER_LISTENER: &str =
    "Symfony\\Component\\Notifier\\EventListener\\NotificationLoggerListener";
const NOTIFIER: &str = "Symfony\\Component\\Notifier\\Notifier";
const NOTIFIER_HANDLER: &str = "Symfony\\Bridge\\Monolog\\Handler\\NotifierHandler";
const NOTIFIER_INTERFACE: &str = "Symfony\\Component\\Notifier\\NotifierInterface";
const PUSH_CHANNEL: &str = "Symfony\\Component\\Notifier\\Channel\\PushChannel";
const PUSH_MESSAGE: &str = "Symfony\\Component\\Notifier\\Message\\PushMessage";
const SEND_FAILED_MESSAGE_TO_NOTIFIER_LISTENER: &str =
    "Symfony\\Component\\Notifier\\EventListener\\SendFailedMessageToNotifierListener";
const SMS_CHANNEL: &str = "Symfony\\Component\\Notifier\\Channel\\SmsChannel";
const SMS_MESSAGE: &str = "Symfony\\Component\\Notifier\\Message\\SmsMessage";
const TEXTER: &str = "Symfony\\Component\\Notifier\\Texter";
const TEXTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\TexterInterface";
const TRANSPORT: &str = "Symfony\\Component\\Notifier\\Transport";
const TRANSPORTS: &str = "Symfony\\Component\\Notifier\\Transport\\Transports";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("notifier"), Some(NOTIFIER))?
        .args(php_array![
            tagged_locator("notifier.channel", Some("channel"), PhpArray::new(), true),
            service("notifier.channel_policy").ignore_on_invalid()
        ])?;
    services.alias(NOTIFIER_INTERFACE, "notifier")?;
    services.alias(ADMIN_RECIPIENTS_PROVIDER_INTERFACE, "notifier")?;
    services
        .set(Some("notifier.channel_policy"), Some(CHANNEL_POLICY))?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("notifier.flash_message_importance_mapper"),
            Some(DEFAULT_FLASH_MESSAGE_IMPORTANCE_MAPPER),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(Some("notifier.channel.browser"), Some(BROWSER_CHANNEL))?
        .args(php_array![
            service("request_stack"),
            service("notifier.flash_message_importance_mapper")
        ])?
        .tag("notifier.channel", php_array!["channel" => "browser"])?;
    services
        .set(Some("notifier.channel.chat"), Some(CHAT_CHANNEL))?
        .args(php_array![
            service("chatter.transports"),
            abstract_arg("message bus")
        ])?
        .tag("notifier.channel", php_array!["channel" => "chat"])?;
    services
        .set(Some("notifier.channel.sms"), Some(SMS_CHANNEL))?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus")
        ])?
        .tag("notifier.channel", php_array!["channel" => "sms"])?;
    services
        .set(Some("notifier.channel.email"), Some(EMAIL_CHANNEL))?
        .args(php_array![
            service("mailer.transports"),
            abstract_arg("message bus")
        ])?
        .tag("notifier.channel", php_array!["channel" => "email"])?;
    services
        .set(Some("notifier.channel.push"), Some(PUSH_CHANNEL))?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus")
        ])?
        .tag("notifier.channel", php_array!["channel" => "push"])?;
    services
        .set(Some("notifier.channel.desktop"), Some(DESKTOP_CHANNEL))?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus")
        ])?
        .tag("notifier.channel", php_array!["channel" => "desktop"])?;
    services
        .set(Some("notifier.monolog_handler"), Some(NOTIFIER_HANDLER))?
        .args(php_array![service("notifier")])?;
    services
        .set(
            Some("notifier.failed_message_listener"),
            Some(SEND_FAILED_MESSAGE_TO_NOTIFIER_LISTENER),
        )?
        .args(php_array![service("notifier")])?;
    services
        .set(Some("chatter"), Some(CHATTER))?
        .args(php_array![
            service("chatter.transports"),
            abstract_arg("message bus"),
            service("event_dispatcher").ignore_on_invalid()
        ])?;
    services.alias(CHATTER_INTERFACE, "chatter")?;
    services
        .set(Some("chatter.transports"), Some(TRANSPORTS))?
        .factory(php_array![
            service("chatter.transport_factory"),
            "fromStrings"
        ])?
        .args(php_array![PhpArray::new()])?;
    services
        .set(Some("chatter.transport_factory"), Some(TRANSPORT))?
        .args(php_array![tagged_iterator(
            "chatter.transport_factory",
            None,
            PhpArray::new(),
            true
        )])?;
    services
        .set(
            Some("chatter.messenger.chat_handler"),
            Some(MESSAGE_HANDLER),
        )?
        .args(php_array![service("chatter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array!["handles" => CHAT_MESSAGE],
        )?;
    services
        .set(Some("texter"), Some(TEXTER))?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus"),
            service("event_dispatcher").ignore_on_invalid()
        ])?;
    services.alias(TEXTER_INTERFACE, "texter")?;
    services
        .set(Some("texter.transports"), Some(TRANSPORTS))?
        .factory(php_array![
            service("texter.transport_factory"),
            "fromStrings"
        ])?
        .args(php_array![PhpArray::new()])?;
    services
        .set(Some("texter.transport_factory"), Some(TRANSPORT))?
        .args(php_array![tagged_iterator(
            "texter.transport_factory",
            None,
            PhpArray::new(),
            true
        )])?;
    services
        .set(Some("texter.messenger.sms_handler"), Some(MESSAGE_HANDLER))?
        .args(php_array![service("texter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array!["handles" => SMS_MESSAGE],
        )?;
    services
        .set(Some("texter.messenger.push_handler"), Some(MESSAGE_HANDLER))?
        .args(php_array![service("texter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array!["handles" => PUSH_MESSAGE],
        )?;
    services
        .set(
            Some("notifier.notification_logger_listener"),
            Some(NOTIFICATION_LOGGER_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag("kernel.test_state", php_array!["keep" => true])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => php_array!["profiler", "test.client"]],
        )?;
    services
        .set(
            Some("texter.messenger.desktop_handler"),
            Some(MESSAGE_HANDLER),
        )?
        .args(php_array![service("texter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array!["handles" => DESKTOP_MESSAGE],
        )?;

    Ok(())
}
