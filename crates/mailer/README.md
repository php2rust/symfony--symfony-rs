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
| `Mailer` without a message bus | `Mailer.php` | MailerTest::testRejectMessage |
| The listeners: `EnvelopeListener`, `MessageListener` (header rules, body renderer), `MessageLoggerListener`, `DkimSignedMessageListener`, `SmimeSignedMessageListener`, `SmimeEncryptedMessageListener` (on symfony-mime's signers) | `EventListener/*.php` | the listener tests |

Not ported yet: the message bus path (`SendEmailMessage`,
`MessageHandler`, stamps, `MessengerTransportListener`), the SMTP,
sendmail and native transports and their factories, `AbstractApiTransport`,
`mailer:test`, the data collector, and twig-bridge's `TemplatedEmail`.
