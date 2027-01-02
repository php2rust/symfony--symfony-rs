<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-beanstalkd-messenger

Port of [symfony/beanstalkd-messenger](https://github.com/symfony/beanstalkd-messenger)
v8.2.3 (`634fe80b`): the Beanstalkd transport of symfony/messenger. The
split repository has no v8.1.13 to v8.1.15 tags: its v8.1.12 tree is the
same as `src/Symfony/Component/Messenger/Bridge/Beanstalkd` of the
monorepo at v8.1.15.

The Beanstalkd client is the Rust port of pda/pheanstalk
([php2rust/pheanstalk--pheanstalk-rs](https://github.com/php2rust/pheanstalk--pheanstalk-rs)).

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection` (`from_dsn()`, `new()`; `send()`, `get()`, `ack()`, `reject()`, `keepalive()`, `get_message_count()`, `get_message_priority()`, `get_tube()`) |
| the methods of `Connection` that the receiver and sender call | `ConnectionInterface` (what upstream's tests mock) |
| the Pheanstalk client that `Connection` takes | `BeanstalkdClient` (subscriber, publisher and manager traits of pheanstalk) |
| `BeanstalkdReceiver`, `BeanstalkdSender`, `BeanstalkdTransport`, `BeanstalkdTransportFactory` | the same |
| `BeanstalkdPriorityStamp`, `BeanstalkdReceivedStamp` | the same |
| the envelope array (`id`, `body`, `headers`) that `get()` returns | `BeanstalkdEnvelope` |
| Pheanstalk exceptions given as `previous` | `PheanstalkThrowable` |
| the exceptions of the transport | symfony-messenger's `MessengerException` with upstream's messages |

What differs from PHP: upstream holds and restores PHP's async signal
dispatch (`pcntl_async_signals()`) while a command is in flight. Rust has
no PHP signal handlers, so `Connection` does not do this. A keepalive that
comes while a command is in flight is skipped, as upstream does.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.

## Tests

`tests/` holds 54 upstream tests. The mocks of the Pheanstalk client,
`Connection` and `SerializerInterface` are in `tests/support.rs`.

N/A: the 3 `ConnectionTest` tests that send pcntl signals while a command
is in flight (`testTheKeepaliveRaisedWhileACommandIsInFlightIsSentAfterIt`,
`testItDispatchesTheSignalsRaisedWhileACommandIsInFlight`,
`testItRestoresSignalDispatchingWhenACommandThrows`).
