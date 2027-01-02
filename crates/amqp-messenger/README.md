<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-amqp-messenger

Port of [symfony/amqp-messenger](https://github.com/symfony/amqp-messenger)
v8.2.3 (`d2dfac73`): the AMQP (RabbitMQ) transport of symfony/messenger.
The split repository has no v8.1.13 to v8.1.15 tags: its v8.1.12 tree is
the same as `src/Symfony/Component/Messenger/Bridge/Amqp` of the
monorepo at v8.1.15.

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection` (`from_dsn()`, `new()`; `publish()`, `publish_batch()`, `get()`, `consume()`, `ack()`, `nack()`, `setup()`, `count_messages_in_queues()`, `purge_queues()`, `keepalive()`, `close()`, `channel()`, `queue()`, `exchange()`, `clear()`) |
| the methods of `Connection` that the receiver and sender call | `ConnectionInterface` (what upstream's tests mock) |
| `AmqpFactory` | `transport::AmqpFactory` (trait) and `DefaultAmqpFactory` (the lapin client) |
| `AmqpReceiver`, `AmqpSender`, `AmqpTransport`, `AmqpTransportFactory` | the same |
| `AmqpStamp`, `AmqpPriorityStamp`, `AmqpReceivedStamp` | the same |
| ext-amqp's `\AMQPConnection`, `\AMQPChannel`, `\AMQPQueue`, `\AMQPExchange` | `ext_amqp::AmqpConnection`, `AmqpChannel`, `AmqpQueue`, `AmqpExchange` (traits) |
| `\AMQPEnvelope`, the `AMQP_*` constants, `\AMQPException` and its subclasses | `ext_amqp::AmqpEnvelope`, the constants, `AmqpException` |
| the exceptions of the transport | symfony-messenger's `MessengerException` with upstream's messages |

`lapin_client` implements the ext-amqp traits on the
[lapin](https://crates.io/crates/lapin) client (AMQP 0-9-1, its own tokio
runtime per connection). What differs from ext-amqp:

- `pconnect()` and `pdisconnect()` work as `connect()` and `disconnect()`.
- `verify=false` is refused: lapin's TLS always checks the broker's
  certificate.
- There is no php.ini: `amqp.cacert` is never set, so `amqps://` needs the
  `cacert` option.
- The texts of the client's own errors are lapin's, in ext-amqp's formats.

symfony-messenger's `RejectRedeliveredMessageMiddleware` reads the
redelivery flag of an `AmqpReceivedStamp` through
`StampInterface::is_amqp_redelivery()`.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.

## Tests

`tests/` holds the upstream tests. The mocks of the ext-amqp classes,
`AmqpFactory` (and upstream's `TestAmqpFactory`), `Connection` and
`SerializerInterface` are in `tests/support.rs`. `AmqpExtIntegrationTest`
runs against a RabbitMQ broker at `MESSENGER_AMQP_DSN` (for example
`amqp://guest:guest@localhost:5672/%2f/messages`, with
`docker run --rm -p 5672:5672 rabbitmq:4-alpine`) and skips without one,
one test at a time.

N/A: `AmqpExtIntegrationTest::testItReceivesSignals` (a PHP script in a
child process, stopped with a pcntl signal) and
`testClosingAPersistentTransportThatDidNotConsumeKeepsItsConnection` (no
persistent connections).
