# PHP MongoDB driver

Private workspace crate (`symfony-php-mongodb`): ext-mongodb's
`MongoDB\Driver\Manager`, the part the Symfony ports call, over MongoDB's
wire protocol (`OP_MSG` with BSON documents, MongoDB 3.6 and later). It
ports no PHP file. symfony/lock (`symfony_lock::mongodb`, which re-exports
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

Not ported: authentication (a URI with a user name is refused), TLS,
`mongodb+srv://` URIs, replica set discovery and server selection by read
preference (the first host that answers takes every command), retries of a
write after a network error, and the URI and driver options.
