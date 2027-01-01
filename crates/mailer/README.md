<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Mailer

Private workspace crate: a port of `symfony/mailer` v8.2.2 (`68bb6caa`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use php2rs_rustfony_mailer::{SharedMessage, Transport};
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
| `SmtpTransport`: HELO, MAIL FROM (SMTPUTF8), RCPT TO, DATA with dot-stuffing (`AbstractStream::replace()`), the server's message id, NOOP after `$pingThreshold` seconds (and a reconnect when the server queued another reply), a new connection after `$restartThreshold` messages, RSET after an unexpected reply and a closed connection after a 421 or a read failure, `assertResponseCode()` (`sscanf('%3d')`), `setLocalDomain()`; a PHP subclass that overrides `executeCommand()` is a `CommandHook` | `Transport/Smtp/SmtpTransport.php` | SmtpTransportTest |
| `EsmtpTransport`: EHLO with the HELO fallback, the capabilities, STARTTLS, `requireTls`, authentication with the CRAM-MD5, LOGIN, PLAIN and XOAUTH2 authenticators (in order, RSET after each refusal, the error texts and codes); `EsmtpTransportFactory` (`auto_tls`, `require_tls`, `verify_peer`, `peer_fingerprint`, `source_ip`, `local_domain`, `max_per_second`, `restart_threshold`, `ping_threshold`) | `Transport/Smtp/EsmtpTransport*.php`, `Transport/Smtp/Auth/*.php` | EsmtpTransportTest, EsmtpTransportFactoryTest, TransportTest |
| The streams: `AbstractStream` (writes, `fgets()` reads with the timeout, closed and read errors, the debug log, `hasPendingData()`), `SocketStream` (TCP, `ssl://` and STARTTLS, with the context's `ssl` options and PHP's warning texts, on compatibility-tools' module `http_stream`: TLS 1.2 and 1.3, no server that PHP does not trust; `bindto`), `ProcessStream` (`/bin/sh -c` as `proc_open()`; output and error read by threads; the exit code at `terminate()`) | `Transport/Smtp/Stream/*.php` | AbstractStreamTest, SocketStreamTest (the cafile test against a local listener: upstream needs the internet); `tests/smtp/stream/tls_trust_test.rs` against PHP 8.4.27 (`scripts/record.sh tls-trust`) |
| `SendmailTransport` (`-bs` through `SmtpTransport`, `-t` with `-f`, `--` and the recipients as `escapeshellarg()` arguments, `\r\n` to `\n`, dot-stuffing without `-i`), `SendmailTransportFactory`, `NativeTransportFactory` (`ini_get()` is a function given to the factory, PHP's defaults otherwise: `sendmail_path` is `/usr/sbin/sendmail -t -i`) | `Transport/SendmailTransport*.php`, `Transport/NativeTransportFactory.php` | SendmailTransportTest (shell-script fakes of the PHP fixtures), SendmailTransportFactoryTest, NativeTransportFactoryTest |
| `RemoteTemplateEmail`, `RemoteTemplate` and `RemoteTemplateTransportInterface` (a transport class says with a declaration that it renders remote templates), `TrackingHeader` | `RemoteTemplate*.php`, `Transport/RemoteTemplateTransportInterface.php`, `Header/TrackingHeader.php` | the ports of their tests and of the bridges' |
| The `rate_limiter` of a transport (feature `rate-limiter`), the global clock of symfony/clock for throttling and retry periods (feature `clock`), `close()` and `stop()` of `Transports`, `RoundRobinTransport` and `SendmailTransport` | `Transport/*.php` | AbstractTransportTest, RoundRobinTransportTest, TransportsTest |
| The PGP/MIME listeners and `InMemoryPgpPublicKeyRepository` (feature `pgp`), `InMemorySmimeCertificateRepository`, what to do for a recipient without a certificate or key (`send_unencrypted`, `fail`, `encrypt`, `skip`), the encryption for the sender | `EventListener/Pgp*.php`, `EventListener/Smime*.php`, `EventListener/InMemory*.php` | the listener tests |
| The listeners: `EnvelopeListener`, `MessageListener` (header rules, body renderer), `MessageLoggerListener`, `DkimSignedMessageListener`, `SmimeSignedMessageListener`, `SmimeEncryptedMessageListener` (on symfony-mime's signers) | `EventListener/*.php` | the listener tests |
| Run-time services for the container (feature `dependency-injection`): `mailer.mailer`, `mailer.transports` (`Transport::fromStrings()`; the transports are made at the first send, because the factory iterator cannot resolve while the container builder makes a service), `mailer.messenger.message_handler`, the listeners, the transport factories | `Resources/config/mailer*.php` of FrameworkBundle | FrameworkBundle MailerTest |
| `MessageDataCollector` (feature `data-collector`): the logged events, with the messages as serialized mime data | `DataCollector/MessageDataCollector.php` | FrameworkBundle MailerTest |
| The mailer panel's objects (`data_collector::template_objects`): `getEvents()` read back from the stored data as `MessageEvents`, `MessageEvent`, envelope, address, message, headers and part objects with the methods the profiler's mailer panel calls; `base64Encode()` | `DataCollector/MessageDataCollector.php` | WebProfilerBundle MailerPanelTest |
| `Test\Constraint\EmailCount` and `EmailIsQueued` (texts of `toString()` and `failureDescription()`) | `Test/Constraint/*.php` | FrameworkBundle MailerTest |

| `AbstractHttpTransport` (the client, `HttpClient::create()` when none is given; the response's `debug` info appended to the message or to the `HttpTransportException`) and `AbstractApiTransport` (only a `Message` is sent, `MessageConverter::toEmail()`) (feature `http-client`) | `Transport/AbstractHttpTransport.php`, `Transport/AbstractApiTransport.php`, `Exception/HttpTransportException.php` | AbstractApiTransportTest |
| The `mailer:test` command (feature `console`) | `Command/MailerTestCommand.php` | MailerTestCommandTest |
| `MailerBundle`, its compiler pass and the constructors of its services (feature `dependency-injection`); each bridge has `dependency_injection::register_classes()` | `MailerBundle.php`, `Resources/config/*.php`, `DependencyInjection/*.php` | ConfigurationTest, RemoveMissingDependenciesPassTest, MailerBundleTest |
| `send()` of a mailer service, called by name with an email that is a PHP object (`symfony_mime::objects::EmailObject`); an envelope is refused (`objects`, feature `dependency-injection`) | `MailerInterface.php` | 5 cases recorded from PHP 8.5 (`tests/objects_by_name.rs`, `scripts/record.sh objects-by-name`) |

`AbstractTransport` refuses a twig-bridge `TemplatedEmail` that was not
rendered (an `Email` whose subclass state is not rendered:
`symfony_mime::EmailSubclass`).

PHP's `openssl` extension is taken as loaded: `MailerBundle` knows the cipher
names from a fixed table. The PGP/MIME listeners of the container take only the
closure of a `PgpSigner` or `PgpEncrypter` service. An application makes the
value of its own transport factory service with
`dependency_injection::transport_factory_value()`, and declares the classes of
the bridges that it uses to its class registry: PHP finds them with
`class_exists()`.
