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

- The client is the one of this workspace (`symfony-php-mongodb`). It has
  no authentication, no TLS, no `mongodb+srv://` hosts and no URI options:
  a DSN with an account or this scheme fails at the first use, and other
  options of the DSN have no effect. It sends no driver information to the
  server, and does not repeat a write after a network error.
- `get()` gives a list. The worker reads the messages with `get_lazily()`,
  which claims each message when the worker is ready for it, as upstream's
  generator does.

`MongoDbTransportIntegrationTest` runs against the server at `MONGODB_URI`
(`mongodb://localhost:27017` by default) and skips without one.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.
