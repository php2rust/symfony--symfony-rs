<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mongodb-messenger

Port of [symfony/mongodb-messenger](https://github.com/symfony/mongodb-messenger)
v8.2.0: a transport of symfony/messenger that keeps its queue in a MongoDB
collection.

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection`, and the trait `transport::ConnectionInterface` that the receiver and the sender use |
| `MongoDbReceiver`, `MongoDbSender`, `MongoDbTransport`, `MongoDbTransportFactory` | the same in `transport` |
| `MongoDbReceivedStamp`, `MongoDbSessionStamp` | the same in `stamp` |
| `MongoDB\Client`, `MongoDB\Collection` | `transport::{Client, ClientInterface, CollectionInterface}`: the methods that the transport calls |
| `MongoDB\Driver\Manager`, `Session`, `BSON\ObjectId` | `symfony_php_mongodb::{Manager, Session, ObjectId}` |

The feature `console` runs the handlers of the signals that
symfony/console's `pcntl` emulation held while the transport waited for the
server.

Differences from PHP:

- A command has at most 16 MB of documents (PHP: 48 MB), so a large batch
  takes more commands. The result is the same.
- `get()` gives a list. The worker reads the messages with `get_lazily()`,
  which claims each message when the worker is ready for it, as upstream's
  generator does.

`MongoDbTransportIntegrationTest` runs against the server at `MONGODB_URI`
(`mongodb://localhost:27017` by default) and skips without one.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.
