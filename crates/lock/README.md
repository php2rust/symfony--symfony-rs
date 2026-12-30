<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Lock

Private workspace crate: a port of `symfony/lock` v8.2.1 (`1304282f`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_lock::store::FlockStore;
use php2rs_rustfony_lock::{LockFactory, LockInterface};

let factory = LockFactory::new(Arc::new(FlockStore::new(None).unwrap()));
let lock = factory.create_lock("pdf-invoice-generation", Some(300.0), true);
assert!(lock.acquire(false).unwrap());
// A second lock on the resource conflicts, even in this process.
let other = factory.create_lock("pdf-invoice-generation", Some(300.0), true);
assert!(!other.acquire(false).unwrap());
lock.release().unwrap();
```

| Contract | Source | Evidence |
|---|---|---|
| `Key`: resource, state, lifetime (`reduceLifetime()` keeps the earliest expiry), `__serialize()` / `__unserialize()` including the private-name payloads of older versions, `UnserializableKeyException`, a `\Stringable` resource refused before it is converted | `Key.php` | KeyTest |
| `Lock`: blocking and non-blocking acquire (100 ms ± 10 ms retries on stores that cannot wait), read locks with the fallback to write locks, TTL refresh, release checks, the log messages and their contexts, auto-release when the last handle is dropped (`__destruct()`) | `Lock.php`, `LockInterface.php`, `SharedLockInterface.php` | LockTest (31) |
| `LockFactory`, `NoLock` | `LockFactory.php`, `NoLock.php` | LockFactoryTest |
| Stores: in memory (read locks, promotion, demotion), `flock()` files (PHP's file names, read locks, blocking waits, promotion that releases a failed read lock, directory checks, `with_remove_on_release()`: the file of an exclusive lock removed on release, and the locked file compared with the one at its path), combined stores with the consensus and unanimous strategies, the null store | `Store/InMemoryStore.php`, `Store/FlockStore.php`, `Store/CombinedStore.php`, `Store/NullStore.php`, `Strategy/*.php`, `Test/AbstractStoreTestCase.php` | InMemoryStoreTest, FlockStoreTest, FlockStoreRemoveOnReleaseTest, CombinedStoreTest (12 of 29), NullStoreTest, the strategy tests |
| `RedisStore` (feature `redis`): write and read locks in a sorted set per resource, upstream's Lua scripts byte for byte (`EVALSHA`, `SCRIPT LOAD` after `NOSCRIPT`), the server's `TIME` check, `WRONGTYPE` and other error replies as `LockStorageException`, the reserved `__write__` member, the Symfony 5.1 string keys refused; over symfony/cache's `\Redis`, `RedisProxy`, `\RedisArray`, `\RedisCluster` and Predis clients | `Store/RedisStore.php`, `Tests/Store/ExpiringStoreTestTrait.php` | RedisStoreTest, RedisArrayStoreTest, RedisClusterStoreTest, PredisStoreWithExceptionsTest, PredisStoreWithoutExceptionsTest (16 of 17), CombinedStoreTest (29 of 29), RedisProxyStoreFactoryTest |
| `MemcachedStore` (feature `memcached`): one key per lock (`add()`, then `cas()` to refresh or release it), expirations over 30 days as a Unix time capped at 2038, key names that memcached rejects hashed (text or binary protocol, prefix included); over symfony/cache's ext-memcached client or a `MemcachedInterface` | `Store/MemcachedStore.php` | MemcachedStoreTest (14 of 15) |
| `PdoStore` (feature `pdo`): one row per lock (key name, unique token, expiry from the database clock), the SQL of each driver (`sqlite`, `pgsql`, `mysql`, `oci`, `sqlsrv`), `INSERT ... ON CONFLICT` on PostgreSQL so a conflict does not abort a surrounding transaction, the table made on first use, the garbage collection probability; over a `PdoInterface` (PDO's methods that the store calls) with a `Pdo` for `sqlite:`, `pgsql:` and `mysql:` DSNs | `Store/PdoStore.php`, `Store/DatabaseTableTrait.php` | PdoStoreTest (19 of 20) |
| `DoctrineDbalStore` (feature `doctrine-dbal`): the same table over a Doctrine DBAL connection or URL, the table made with DBAL's schema (also inside a transaction on PostgreSQL, SQLite and SQL Server), `configureSchema()` | `Store/DoctrineDbalStore.php` | DoctrineDbalStoreTest (25 of 26) |
| `MongoDbStore` (feature `mongodb`): one document per lock (`_id`, `token`, `expires_at`), an upsert that takes the lock when it is ours or expired (a duplicate key is a conflict), the TTL index (`createTtlIndex()`, made by `save()` with the `gcProbability`), the database from the URI path and the collection from its query (taken out of the URI given to the driver); from a URI, a `Manager` or the `Client`, `Database` and `Collection` traits; over the workspace's own `MongoDB\Driver\Manager` (`php2rs-rustfony-mongodb-driver`, re-exported as `mongodb`: BSON, `OP_MSG` commands, bulk writes, queries) | `Store/MongoDbStore.php` | MongoDbStoreTest (18 of 18), MongoDbStoreDsnTest (6 of 7), MongoDbStoreFactoryTest (2 of 2) |
| `ZookeeperStore` (feature `zookeeper`): one ephemeral node per lock at the root (`/` in a resource made `-` and the SHA-1 added, the empty resource as its SHA-1), owned by the session (no expiry), `createConnection()` for `zookeeper://` DSNs; over the crate's own `\Zookeeper` client (`zookeeper` module: a session with pings, `create()`, `get()`, `delete()`, the C client's error codes) | `Store/ZookeeperStore.php` | ZookeeperStoreTest (12 of 12), ZookeeperStoreFactoryTest (3 of 3) |
| `PostgreSqlStore` (feature `pdo`) and `DoctrineDbalPostgreSqlStore` (feature `doctrine-dbal`): PostgreSQL advisory locks (`crc32()` of the key), read locks, blocking waits, promotion and demotion that keep the old lock when they fail, one `InMemoryStore` per connection (freed with the connection), locks the session lost forgotten; `pgsql+advisory` DSNs | `Store/PostgreSqlStore.php`, `Store/DoctrineDbalPostgreSqlStore.php` | PostgreSqlStoreTest (21 of 21), DoctrineDbalPostgreSqlStoreTest (23 of 23) |
| `MysqlStore` (feature `pdo`) and `DoctrineDbalMysqlStore` (feature `doctrine-dbal`): MySQL and MariaDB advisory locks (`GET_LOCK()` of the key's SHA-256), blocking waits, no read locks, one `InMemoryStore` per connection; `mysql+advisory` DSNs | `Store/MysqlStore.php`, `Store/DoctrineDbalMysqlStore.php` | MysqlStoreTest, DoctrineDbalMysqlStoreTest |
| `StoreFactory::createStore()` for DSNs (Redis DSNs through symfony/cache's `createConnection()`, lazy; PDO DSNs, Doctrine URLs, `pgsql+advisory` DSNs and Memcached, `mongodb` and `zookeeper://` DSNs, which connect on first use) and Redis, `\Memcached`, `\PDO`, DBAL, `MongoDB\Collection` and `\Zookeeper` connection objects (`create_store_for`, and `create_advisory_store_for` for `$advisory`); the DSN never appears in an error | `Store/StoreFactory.php` | StoreFactoryTest (2 of 3) |
| `LockKeyNormalizer` (feature `serializer`), with the XML encoder's empty strings and numeric strings | `Serializer/LockKeyNormalizer.php` | LockKeyNormalizerTest |
| Exceptions and their classes (`Exception::is_a`) | `Exception/*.php` | the tests above |
| Feature `dependency-injection`: the container constructors of `LockFactory` (`setLogger()`), `FlockStore` and `InMemoryStore`, and the factory `StoreFactory::createStore()` for a DSN (`with_create_store()` lets the crate that has a connection object give its store); `as_any()` tells a store's class | `Resources/config/lock.php` of symfony/framework-bundle | FrameworkBundle SchedulerTest, `tests/dependency_injection_test.rs` |
| `LockBundle` and its `Resources/config/lock.php` (feature `dependency-injection`); `CloseableStore` gives a store's `close()`, which the kernel calls at shutdown | `LockBundle.php` | LockBundleTest, LockBundleExtensionTest, ConfigurationTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |
| symfony/console's `LockableTrait` (feature `console`, as console cannot depend on lock): `lock($name, $blocking)` with the command's name by default, `release()`, one lock at a time (`LogicException`), a `FlockStore` factory unless the command sets its own (`LockFactoryInterface`); `SemaphoreStore` is not supported here | symfony/console `Command/LockableTrait.php` | symfony/console LockableTraitTest (13 of 13) |

462 upstream tests are ported and 56 are n/a: 41 of them are the Relay
tests (Relay is not ported, as in symfony/cache). The MySQL daylight
saving time tests need a server at `MYSQL_HOST` with its time zone
tables loaded; the MySQL advisory lock tests need the server only. The Redis tests need a
server at `REDIS_HOST` (and `REDIS_CLUSTER_HOSTS` for the cluster), the
Memcached tests one at `MEMCACHED_HOST` (port 11211), the ZooKeeper
tests one at `ZOOKEEPER_HOST` (port 2181), the MongoDB tests one at
`MONGODB_URI` (and at `mongodb://localhost/`), and the PostgreSQL
tests one at `POSTGRES_HOST` (user `postgres`, password `password`); they
skip without one, and run one at a time, as they share the server and
the key names.

## Differences

- **Store features.** `StoreFactory::create_store()` throws a
  `LogicException` that names the store class for the DSNs of a store
  whose feature is off. Connection objects go to
  `StoreFactory::create_store_for()` (PHP's `createStore(object)`).
- **MongoDB store.** Its private `uri`, `namespace` and `options` are read
  with getters. `uriOptions` and `driverOptions` are the field `client` of
  the options.
- **Closing a store.** `close()` is a method of each store that has one
  (as in PHP, no interface declares it). `PostgreSqlStore` and
  `MysqlStore` return a `Result` from it.
- **ZooKeeper exception messages.** Upstream gives the
  `ZookeeperException` to the lock exception as its message, so PHP's
  message is the whole string form of the exception (file, line, stack
  trace). Here it is `<class>: <message>`, for example
  `ZookeeperException: node exists`.
- **ZooKeeper client.** The `\Zookeeper` client has no watches,
  authentication or read-only sessions, and does not move a session to
  another server: after a connection loss, the next call opens a new
  session.
- **Relay.** `RedisStore` takes no `Relay\Relay` or `Relay\Cluster`
  connection: Relay is not ported (as in symfony/cache).
- **Predis `SCRIPT LOAD`.** The store loads a script on a Predis client
  with a raw command; its error reply becomes the same
  `LockStorageException` that upstream's `handlePredisError()` makes,
  with or without the `exceptions` option.
- **PDO.** `PdoStore` takes a `PdoInterface`: the PDO methods the store
  calls (`prepare()`, `exec()`, the error mode, the driver name,
  `inTransaction()`). `php2rs_rustfony_lock::pdo` is the workspace's
  `php2rs-ext-pdo` crate (shared with http-foundation's
  `PdoSessionHandler`), whose `Pdo` opens `sqlite:` and `pgsql:` DSNs
  with the Doctrine DBAL port's PDO drivers; other drivers give PDO's
  `could not find driver`.
- **Advisory lock registry.** PHP keeps the `InMemoryStore` of a
  connection in a `WeakMap`. Here a registry holds it with a weak handle
  of the connection: the entry goes when the store that holds the last
  handle of the connection is dropped, or at the next lookup once the
  connection is gone. `db_connection_options` of `PostgreSqlStore` and
  `MysqlStore` is not taken (`Pdo` has no driver options).
- **Semaphores.** System V semaphores need the C library, which this
  workspace does not call (no `unsafe`): `SemaphoreStore::is_supported()`
  is false and the constructor throws upstream's `InvalidArgumentException`,
  as PHP without ext-sysvsem does. Its tests are n/a.
- **Blocking tests.** `testBlockingLocks` and the waiting processes of
  FlockStoreRemoveOnReleaseTest run the second locker in a thread
  instead of a forked process; a `flock()` lock belongs to the open file,
  so the conflict is the same.
- **Store interfaces.** `$store instanceof BlockingStoreInterface` (and the
  other optional interfaces) is `as_blocking()` (`as_shared()`,
  `as_blocking_shared()`) on `PersistingStoreInterface`.
- **Errors.** Store methods return `Result<_, Exception>`; an `Exception`
  is a handle (clones are the same object, `Exception::same`). Errors in
  `Drop` (PHP's destructor) are dropped.
