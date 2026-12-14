# Symfony Mailer

Private workspace crate: a port of `symfony/mailer` v8.1.7 (`8783380e`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use symfony_mailer::{SharedMessage, Transport};
use symfony_mime::raw_message::RawMessage;

let transport = Transport::from_dsn("null://null", None, None).unwrap();
assert_eq!("null://", transport.to_string());
let message = SharedMessage::from(RawMessage::new("Some raw email message"));
// a raw message needs an explicit envelope
assert!(transport.send(&message, None).is_err());
```

A PHP object that is shared (a message, an envelope, a transport) is an
`Arc` here: `SharedMessage`, `EnvelopeRef`, `SharedTransport`. `clone`
in PHP is `clone_message()` and `clone_envelope()`.

| Contract | Source | Evidence |
|---|---|---|
| The exceptions as one error with a class (`TransportException`, `InvalidArgumentException`, `LogicException`, `IncompleteDsnException`, `UnsupportedSchemeException` with the bridge packages, ...), and the debug text of transport exceptions | `Exception/*.php` | UnsupportedSchemeExceptionTest |
| `Envelope` and `DelayedEnvelope` (the sender and recipients read from the message headers until set) | `Envelope.php`, `DelayedEnvelope.php` | EnvelopeTest |
| `SentMessage` (a copy of a `Message` with a `Message-ID`, as a `RawMessage`) | `SentMessage.php` | SentMessageTest |
| `MessageEvent` (reject, queued), `SentMessageEvent`, `FailedMessageEvent`, `MessageEvents` | `Event/*.php` | the transport and listener tests |
| `AbstractTransport` (events around `doSend()`, throttling of `setMaxPerSecond()`), `NullTransport`, `RoundRobinTransport` and `FailoverTransport` (dead transports by object, retry period), `Transports` (`X-Transport` header) | `Transport/*.php` | AbstractTransportTest, NullTransportTest, RoundRobinTransportTest, FailoverTransportTest, TransportsTest |
| `Dsn` (`parse_url()`, `rawurldecode()`, `parse_str()`, `FILTER_VALIDATE_BOOLEAN` from php-value) | `Transport/Dsn.php` | DsnTest |
| `Transport` (`fromString()` with `failover(...)`, `roundrobin(...)` and `retry_period`), `TransportFactoryInterface`, `AbstractTransportFactory`, `NullTransportFactory` | `Transport.php`, `Transport/*Factory*.php` | TransportTest, NullTransportFactoryTest |
| `Mailer`, with a message bus (feature `messenger`: the queued `MessageEvent` on a copy, its stamps, the transport exception of a failed handler) or without | `Mailer.php` | MailerTest |
| `SendEmailMessage`, `MessageHandler` (as a `HandlerDescriptor`; the handled result is `null`), `MessengerTransportListener` (feature `messenger`) | `Messenger/*.php`, `EventListener/MessengerTransportListener.php` | MessageEventsTest, MessengerTransportListenerTest |
| The listeners: `EnvelopeListener`, `MessageListener` (header rules, body renderer), `MessageLoggerListener`, `DkimSignedMessageListener`, `SmimeSignedMessageListener`, `SmimeEncryptedMessageListener` (on symfony-mime's signers) | `EventListener/*.php` | the listener tests |
| Run-time services for the container (feature `dependency-injection`): `mailer.mailer`, `mailer.transports` (`Transport::fromStrings()`; the transports are made at the first send, because the factory iterator cannot resolve while the container builder makes a service), `mailer.messenger.message_handler`, the listeners; the `native`, `sendmail` and `smtp` factories give a `LogicException` when they create a transport (not ported) | `Resources/config/mailer*.php` of FrameworkBundle | FrameworkBundle MailerTest |
| `MessageDataCollector` (feature `data-collector`): the logged events, with the messages as serialized mime data | `DataCollector/MessageDataCollector.php` | FrameworkBundle MailerTest |
| `Test\Constraint\EmailCount` and `EmailIsQueued` (texts of `toString()` and `failureDescription()`) | `Test/Constraint/*.php` | FrameworkBundle MailerTest |

Not ported yet: the SMTP, sendmail and native transports and their factories, `AbstractApiTransport`,
`mailer:test`, the data collector, and twig-bridge's `TemplatedEmail`.
