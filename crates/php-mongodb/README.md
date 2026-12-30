<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# PHP MongoDB driver

Private workspace crate (`php2rs-rustfony-mongodb-driver`): ext-mongodb's
`MongoDB\Driver\Manager`, the part the Symfony ports call, on the port of
the extension (`php2rs-ext-mongodb` of
[mongo-php-library-rs](https://github.com/php2rust/mongodb--mongo-php-library-rs),
which uses the official Rust driver). It ports no PHP file. symfony/lock (`symfony_lock::mongodb`, which re-exports
it), symfony/http-foundation's `MongoDbSessionHandler`, symfony/cache's
`MongoDbAdapter` and symfony/mongodb-messenger use it. MIT.
Unofficial, not affiliated with or endorsed by Symfony, PHP or MongoDB.

- `Manager` runs commands (`executeCommand()`), queries
  (`executeQuery()`) and ordered bulk writes (`executeBulkWrite()` with
  inserts, updates and deletes; the result gives the counts of
  `MongoDB\Driver\WriteResult`).
- `Session` has the commands of a session, and its transactions
  (`startTransaction()`, `commitTransaction()`, `abortTransaction()`).
  `CommandSubscriber` is told the name of each command.
- `Bson` and `Document` are the BSON values, with `Binary`, `ObjectId` and
  `UTCDateTime` (`Bson::DateTime`, milliseconds).
- Errors are `MongoException`s with the extension's classes
  (`BulkWriteException`, `CommandException`,
  `ConnectionTimeoutException`, `InvalidArgumentException`).
- `ClientOptions` has the `uriOptions` and the `driverOptions`:
  authentication, TLS, replica sets and read preferences are those of the
  extension's port, and so are `mongodb+srv://` addresses.

An invalid address gives its error at the first command, not in the
constructor. A thread of an async runtime waits while another thread runs
the command.
