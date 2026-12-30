<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony RemoteEvent

Private workspace crate: a port of `symfony/remote-event` v8.2.0
(`48ec5ce6`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_remote_event::Event;
use php2rs_rustfony_remote_event::event::SmsEvent;

let mut sms = SmsEvent::new(SmsEvent::DELIVERED, "id-1", PhpArray::new());
sms.set_recipient_phone("0102030405");
let event = Event::from(sms);
assert_eq!("delivered", event.get_name());
```

| Contract | Source | Evidence |
|---|---|---|
| `RemoteEvent` (name, id, payload) and its subclasses as one `Event` enum: the mailer delivery and engagement events (date, recipient, metadata, tags, reason, the event-name constants) and `SmsEvent` | `RemoteEvent.php`, `Event/**/*.php` | SmsEventTest |
| `ConsumerInterface`, `PayloadConverterInterface`, `#[AsRemoteEventConsumer]` | `Consumer/ConsumerInterface.php`, `PayloadConverterInterface.php`, `Attribute/AsRemoteEventConsumer.php` | symfony/webhook WebhookControllerTest |
| `ConsumeRemoteEventMessage` (a message-bus object) and `ConsumeRemoteEventHandler` (consumers from a PSR-11 locator, the `LogicException`s of a missing or wrong consumer) | `Messenger/*.php` | tests/messenger.rs |
| Exceptions and their classes | `Exception/*.php` | the tests above |
| `RemoteEventBundle` and its `Resources/config/remote_event.php` (feature `dependency-injection`), with the container constructor of `ConsumeRemoteEventHandler` | `RemoteEventBundle.php` | RemoteEventBundleTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |
