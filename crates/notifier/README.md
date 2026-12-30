<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Notifier

Private workspace crate: a port of `symfony/notifier` v8.2.2
(`4c083635`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_notifier::channel::{Kind, MessageChannel};
use php2rs_rustfony_notifier::notifier::Channels;
use php2rs_rustfony_notifier::transport::NullTransport;
use php2rs_rustfony_notifier::{Notification, Notifier, NotifierInterface};

let chat = MessageChannel::new(Kind::Chat, Some(Arc::new(NullTransport::new(None))), None).unwrap();
let notifier = Notifier::new(Channels::Map(vec![("chat".to_owned(), Arc::new(chat))]), None);
notifier
    .send(&Notification::shared("Hello", &["chat/slack"]), &[])
    .unwrap();
```

A PHP object that is shared (a notification, a message, a transport) is an
`Arc` here; the setters take `&self`. The transport bridges are
crates of their own: `class_exists()` of a bridge factory is false, as in this package alone
(tests mock it with `exception::with_bridge_classes()`).

With 8.2, each bridge has the `ssl` DSN option (`ssl=false` sends over
plain HTTP). In a bridge of one's own, `AbstractTransport::http_scheme()`
and `AbstractTransportFactory::get_ssl()` read it. The feature `clock` makes
the retry period of the round-robin and failover transports follow the
global clock of symfony/clock.

`NotifierBundle` finds a bridge when the application's class registry has the
bridge's classes (`dependency_injection::register_classes()` of its crate). The
bridge for Mercure is a crate of the repository symfony--mercure-rs. An application
makes the value of its own transport factory service with
`dependency_injection::transport_factory_value()`.

| Contract | Source | Evidence |
|---|---|---|
| The exceptions as one error with a class, `UnsupportedSchemeException` with the bridge package map | `Exception/*.php` | UnsupportedSchemeExceptionTest, MultipleExclusiveOptionsUsedExceptionTest |
| `Notification` (importance, emoji, exception subject), the recipients | `Notification/*.php`, `Recipient/*.php` | RecipientTest |
| The chat, SMS, push, desktop and null messages, `SentMessage`; `EmailMessage` (feature `mailer`; a plain `Email`, the branch PHP takes without twig-bridge) | `Message/*.php` | the message tests |
| `ChatChannel`, `SmsChannel`, `PushChannel`, `DesktopChannel` (one `MessageChannel` with a `Kind`), `ChannelPolicy`, `EmailChannel` (feature `mailer`), `BrowserChannel` and the flash message mappers (feature `http-foundation`) | `Channel/*.php`, `FlashMessage/*.php` | AbstractChannelTest, ChannelPolicyTest, BrowserChannelTest |
| `Notifier` (channels as a map or a locator, the policy, admin recipients; each channel is checked and notified before the next, as the PHP generator does) | `Notifier.php` | NotifierTest |
| `Dsn`, `Transport` (`fromDsn()`, `fromDsns()`, `||` and `&&` lists), `AbstractTransport` (events around `doSend()`), `NullTransport`, `FailoverTransport` and `RoundRobinTransport` (dead transports, retry period), `Transports` | `Transport.php`, `Transport/*.php` | DsnTest, TransportTest, FailoverTransportTest, NullTransportTest, NullTransportFactoryTest, TransportsTest, AbstractTransportFactoryTest |
| `Chatter`, `Texter` (transport or bus) | `Chatter.php`, `Texter.php` | ChatterTest, TexterTest |
| The events, `NotificationLoggerListener`, `SendFailedMessageToNotifierListener` and `MessageHandler` (feature `messenger`), the test constraints | `Event/*.php`, `EventListener/*.php`, `Messenger/*.php`, `Test/Constraint/*.php` | FailedMessageEventTest, SentMessageEventTest, the listener tests |
| `NotificationDataCollector` (feature `data-collector`) | `DataCollector/NotificationDataCollector.php` | FrameworkBundle NotificationTest (profiler on) |
| `NotifierBundle`, its compiler pass and the constructors of its services (feature `dependency-injection`): the transports, factories, channels, policy and `Notifier`, the messenger handler and the listeners | `NotifierBundle.php`, `Resources/config/*.php`, `DependencyInjection/*.php` | NotifierBundleTest, FrameworkBundle NotificationTest |
