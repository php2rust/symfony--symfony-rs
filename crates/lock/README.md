# Symfony Lock

Private workspace crate: a port of `symfony/lock` v8.1.12 (`2af66064`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use std::sync::Arc;

use symfony_lock::store::FlockStore;
use symfony_lock::{LockFactory, LockInterface};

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
| Stores: in memory (read locks, promotion, demotion), `flock()` files (PHP's file names, read locks, blocking waits, promotion that releases a failed read lock, directory checks), combined stores with the consensus and unanimous strategies, the null store | `Store/InMemoryStore.php`, `Store/FlockStore.php`, `Store/CombinedStore.php`, `Store/NullStore.php`, `Strategy/*.php`, `Test/AbstractStoreTestCase.php` | InMemoryStoreTest, FlockStoreTest, CombinedStoreTest (12 of 28), NullStoreTest, the strategy tests |
| `RedisStore` (feature `redis`): write and read locks in a sorted set per resource, upstream's Lua scripts byte for byte (`EVALSHA`, `SCRIPT LOAD` after `NOSCRIPT`), the server's `TIME` check, `WRONGTYPE` and other error replies as `LockStorageException`, the reserved `__write__` member, the Symfony 5.1 string keys refused; over symfony/cache's `\Redis`, `RedisProxy`, `\RedisArray`, `\RedisCluster` and Predis clients | `Store/RedisStore.php`, `Tests/Store/ExpiringStoreTestTrait.php` | RedisStoreTest, RedisArrayStoreTest, RedisClusterStoreTest, PredisStoreWithExceptionsTest, PredisStoreWithoutExceptionsTest (16 of 17), CombinedStoreTest (28 of 28), RedisProxyStoreFactoryTest |
| `StoreFactory::createStore()` for DSNs (Redis DSNs through symfony/cache's `createConnection()`, lazy) and Redis connection objects (`create_store_for`); the DSN never appears in an error | `Store/StoreFactory.php` | StoreFactoryTest (2 of 3) |
| `LockKeyNormalizer` (feature `serializer`), with the XML encoder's empty strings and numeric strings | `Serializer/LockKeyNormalizer.php` | LockKeyNormalizerTest |
| Exceptions and their classes (`Exception::is_a`) | `Exception/*.php` | the tests above |
| Feature `dependency-injection`: the container constructors of `LockFactory` (`setLogger()`), `FlockStore` and `InMemoryStore` | `Resources/config/lock.php` of symfony/framework-bundle | FrameworkBundle SchedulerTest |
| symfony/console's `LockableTrait` (feature `console`, as console cannot depend on lock): `lock($name, $blocking)` with the command's name by default, `release()`, one lock at a time (`LogicException`), a `FlockStore` factory unless the command sets its own (`LockFactoryInterface`); `SemaphoreStore` is not supported here | symfony/console `Command/LockableTrait.php` | symfony/console LockableTraitTest (5 of 5) |

194 upstream tests are ported, 12 are n/a and 180 are pending: the tests
of the stores that are not ported yet (Memcached, MongoDB, PDO, Doctrine
DBAL, PostgreSQL, ZooKeeper) and the Relay tests (Relay is not ported,
as in symfony/cache). The Redis tests need a server at `REDIS_HOST` (and
`REDIS_CLUSTER_HOSTS` for the cluster) and skip without one; they run one
at a time, as they share the server and the key names.

## Differences

- **Not ported stores.** `MemcachedStore`, `MongoDbStore`, `PdoStore`,
  `DoctrineDbalStore`, `DoctrineDbalPostgreSqlStore`, `PostgreSqlStore`
  and `ZookeeperStore` are not ported. `StoreFactory::create_store()`
  throws a `LogicException` that names the store class for the DSNs of
  these stores. Connection objects go to `StoreFactory::create_store_for()`
  (PHP's `createStore(object)`), which takes the Redis connections.
- **Relay.** `RedisStore` takes no `Relay\Relay` or `Relay\Cluster`
  connection: Relay is not ported (as in symfony/cache).
- **Predis `SCRIPT LOAD`.** The store loads a script on a Predis client
  with a raw command; its error reply becomes the same
  `LockStorageException` that upstream's `handlePredisError()` makes,
  with or without the `exceptions` option.
- **Semaphores.** System V semaphores need the C library, which this
  workspace does not call (no `unsafe`): `SemaphoreStore::is_supported()`
  is false and the constructor throws upstream's `InvalidArgumentException`,
  as PHP without ext-sysvsem does. Its tests are n/a.
- **Blocking test.** `testBlockingLocks` runs its second locker in a thread
  instead of a forked process; a `flock()` lock belongs to the open file,
  so the conflict is the same.
- **Store interfaces.** `$store instanceof BlockingStoreInterface` (and the
  other optional interfaces) is `as_blocking()` (`as_shared()`,
  `as_blocking_shared()`) on `PersistingStoreInterface`.
- **Errors.** Store methods return `Result<_, Exception>`; an `Exception`
  is a handle (clones are the same object, `Exception::same`). Errors in
  `Drop` (PHP's destructor) are dropped.
