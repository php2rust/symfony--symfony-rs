<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-amazon-sqs-messenger

Port of [symfony/amazon-sqs-messenger](https://github.com/symfony/amazon-sqs-messenger)
v8.2.3 (`baffee33`): the Amazon SQS transport of symfony/messenger. The
split repository has no v8.1.13 to v8.1.15 tags: its v8.1.12 tree is the
same as `src/Symfony/Component/Messenger/Bridge/AmazonSqs` of the
monorepo at v8.1.15.

The SQS client is the Rust port of async-aws/sqs
([php2rust/async-aws--aws-rs](https://github.com/php2rust/async-aws--aws-rs)).

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection` (`from_dsn()`, `new()`; `get()`, `setup()`, `delete()`, `reject()`, `keepalive()`, `get_message_count()`, `send()`, `reset()`, `queue_url()`) |
| the methods of `Connection` that the receiver and sender call | `ConnectionInterface` (what upstream's tests mock) |
| the `SqsClient` that `Connection` takes | `SqsApi` (the SQS operations that `Connection` calls; `SqsClient` implements it) |
| `AmazonSqsReceiver`, `AmazonSqsSender`, `AmazonSqsTransport`, `AmazonSqsTransportFactory` | the same |
| `AmazonSqsFifoStamp`, `AmazonSqsReceivedStamp`, `AmazonSqsXrayTraceHeaderStamp` | the same |
| `Middleware\AddFifoStampMiddleware` | `middleware::AddFifoStampMiddleware` |
| `MessageGroupAwareInterface`, `MessageDeduplicationAwareInterface` | traits of the same name; a PHP message object gives its ids through `getMessageGroupId()` / `getMessageDeduplicationId()` |
| the envelope array (`id`, `body`, `headers`) that `get()` returns | `SqsEnvelope` |
| async-aws exceptions given as `previous` | `AsyncAwsThrowable` |
| the exceptions of the transport | symfony-messenger's `MessengerException` with upstream's messages |
| `assertEquals()` on two connections | `PartialEq` for `Connection` (configuration loosely equal, same queue URL, same client configuration and HTTP client) |

What differs from PHP: upstream holds and restores PHP's async signal
dispatch (`pcntl_async_signals()`) while it talks to SQS. Rust has no PHP
signal handlers, so `Connection` does not do this.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.

## Tests

`tests/` holds 92 upstream tests. The mocks of `SqsClient`, `Connection`
and `SerializerInterface` are in `tests/support.rs`. Mocked SQS answers
are JSON (the SQS protocol of async-aws/sqs v2). `AmazonSqsIntegrationTest`
runs only when `MESSENGER_SQS_DSN` and `MESSENGER_SQS_FIFO_QUEUE_DSN` are
set.

N/A: the 3 `ConnectionTest` tests that send pcntl signals while a request
is in flight (`testItDispatchesTheSignalsRaisedWhileTalkingToSqs`,
`testItHoldsTheSignalsUntilTheRequestIsSent`,
`testItRestoresSignalDispatchingWhenTalkingToSqsThrows`), and
`AmazonSqsTransportFactoryTest::testOptionsAreNotExposedInTrace` (PHP
exception traces with call arguments; Rust errors keep none).
