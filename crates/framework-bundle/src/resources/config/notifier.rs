//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\notifier.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/notifier.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("notifier"),
            Some("Symfony\\Component\\Notifier\\Notifier"),
        )?
        .args(php_array![
            tagged_locator("notifier.channel", Some("channel"), PhpArray::new(), true),
            service("notifier.channel_policy").ignore_on_invalid(),
        ])?;
    services.alias(
        "Symfony\\Component\\Notifier\\NotifierInterface",
        "notifier",
    )?;
    services
        .set(
            Some("notifier.channel_policy"),
            Some("Symfony\\Component\\Notifier\\Channel\\ChannelPolicy"),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("notifier.flash_message_importance_mapper"),
            Some("Symfony\\Component\\Notifier\\FlashMessage\\DefaultFlashMessageImportanceMapper"),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("notifier.channel.browser"),
            Some("Symfony\\Component\\Notifier\\Channel\\BrowserChannel"),
        )?
        .args(php_array![
            service("request_stack"),
            service("notifier.flash_message_importance_mapper"),
        ])?
        .tag("notifier.channel", php_array!["channel" => "browser"])?;
    services
        .set(
            Some("notifier.channel.chat"),
            Some("Symfony\\Component\\Notifier\\Channel\\ChatChannel"),
        )?
        .args(php_array![
            service("chatter.transports"),
            abstract_arg("message bus"),
        ])?
        .tag("notifier.channel", php_array!["channel" => "chat"])?;
    services
        .set(
            Some("notifier.channel.sms"),
            Some("Symfony\\Component\\Notifier\\Channel\\SmsChannel"),
        )?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus"),
        ])?
        .tag("notifier.channel", php_array!["channel" => "sms"])?;
    services
        .set(
            Some("notifier.channel.email"),
            Some("Symfony\\Component\\Notifier\\Channel\\EmailChannel"),
        )?
        .args(php_array![
            service("mailer.transports"),
            abstract_arg("message bus"),
        ])?
        .tag("notifier.channel", php_array!["channel" => "email"])?;
    services
        .set(
            Some("notifier.channel.push"),
            Some("Symfony\\Component\\Notifier\\Channel\\PushChannel"),
        )?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus"),
        ])?
        .tag("notifier.channel", php_array!["channel" => "push"])?;
    services
        .set(
            Some("notifier.channel.desktop"),
            Some("Symfony\\Component\\Notifier\\Channel\\DesktopChannel"),
        )?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus"),
        ])?
        .tag("notifier.channel", php_array!["channel" => "desktop"])?;
    services
        .set(
            Some("notifier.monolog_handler"),
            Some("Symfony\\Bridge\\Monolog\\Handler\\NotifierHandler"),
        )?
        .args(php_array![service("notifier")])?;
    services
        .set(
            Some("notifier.failed_message_listener"),
            Some(
                "Symfony\\Component\\Notifier\\EventListener\\SendFailedMessageToNotifierListener",
            ),
        )?
        .args(php_array![service("notifier")])?;
    services
        .set(
            Some("chatter"),
            Some("Symfony\\Component\\Notifier\\Chatter"),
        )?
        .args(php_array![
            service("chatter.transports"),
            abstract_arg("message bus"),
            service("event_dispatcher").ignore_on_invalid(),
        ])?;
    services.alias("Symfony\\Component\\Notifier\\ChatterInterface", "chatter")?;
    services
        .set(
            Some("chatter.transports"),
            Some("Symfony\\Component\\Notifier\\Transport\\Transports"),
        )?
        .factory(php_array![
            service("chatter.transport_factory"),
            "fromStrings",
        ])?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("chatter.transport_factory"),
            Some("Symfony\\Component\\Notifier\\Transport"),
        )?
        .args(php_array![tagged_iterator(
            "chatter.transport_factory",
            None,
            PhpArray::new(),
            true
        ),])?;
    services
        .set(
            Some("chatter.messenger.chat_handler"),
            Some("Symfony\\Component\\Notifier\\Messenger\\MessageHandler"),
        )?
        .args(php_array![service("chatter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array![
                "handles" => "Symfony\\Component\\Notifier\\Message\\ChatMessage",
            ],
        )?;
    services
        .set(Some("texter"), Some("Symfony\\Component\\Notifier\\Texter"))?
        .args(php_array![
            service("texter.transports"),
            abstract_arg("message bus"),
            service("event_dispatcher").ignore_on_invalid(),
        ])?;
    services.alias("Symfony\\Component\\Notifier\\TexterInterface", "texter")?;
    services
        .set(
            Some("texter.transports"),
            Some("Symfony\\Component\\Notifier\\Transport\\Transports"),
        )?
        .factory(php_array![
            service("texter.transport_factory"),
            "fromStrings",
        ])?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("texter.transport_factory"),
            Some("Symfony\\Component\\Notifier\\Transport"),
        )?
        .args(php_array![tagged_iterator(
            "texter.transport_factory",
            None,
            PhpArray::new(),
            true
        ),])?;
    services
        .set(
            Some("texter.messenger.sms_handler"),
            Some("Symfony\\Component\\Notifier\\Messenger\\MessageHandler"),
        )?
        .args(php_array![service("texter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array![
                "handles" => "Symfony\\Component\\Notifier\\Message\\SmsMessage",
            ],
        )?;
    services
        .set(
            Some("texter.messenger.push_handler"),
            Some("Symfony\\Component\\Notifier\\Messenger\\MessageHandler"),
        )?
        .args(php_array![service("texter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array![
                "handles" => "Symfony\\Component\\Notifier\\Message\\PushMessage",
            ],
        )?;
    services
        .set(
            Some("notifier.notification_logger_listener"),
            Some("Symfony\\Component\\Notifier\\EventListener\\NotificationLoggerListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("texter.messenger.desktop_handler"),
            Some("Symfony\\Component\\Notifier\\Messenger\\MessageHandler"),
        )?
        .args(php_array![service("texter.transports")])?
        .tag(
            "messenger.message_handler",
            php_array![
                "handles" => "Symfony\\Component\\Notifier\\Message\\DesktopMessage",
            ],
        )?;

    Ok(())
}
