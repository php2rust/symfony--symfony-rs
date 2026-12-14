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
| `StoreFactory::createStore()` for DSNs; the DSN never appears in an error | `Store/StoreFactory.php` | StoreFactoryTest (2 of 3) |
| `LockKeyNormalizer` (feature `serializer`), with the XML encoder's empty strings and numeric strings | `Serializer/LockKeyNormalizer.php` | LockKeyNormalizerTest |
| Exceptions and their classes (`Exception::is_a`) | `Exception/*.php` | the tests above |
| Feature `dependency-injection`: the container constructors of `LockFactory` (`setLogger()`), `FlockStore` and `InMemoryStore` | `Resources/config/lock.php` of symfony/framework-bundle | FrameworkBundle SchedulerTest |
| symfony/console's `LockableTrait` (feature `console`, as console cannot depend on lock): `lock($name, $blocking)` with the command's name by default, `release()`, one lock at a time (`LogicException`), a `FlockStore` factory unless the command sets its own (`LockFactoryInterface`); `SemaphoreStore` is not supported here | symfony/console `Command/LockableTrait.php` | symfony/console LockableTraitTest (5 of 5) |

90 upstream tests are ported, 11 are n/a and 285 are pending: the tests
of the stores that need a server (Redis, Memcached, MongoDB, PDO,
Doctrine DBAL, PostgreSQL, ZooKeeper), and the 16 CombinedStoreTest tests
that combine a Redis server.

## Differences

- **Not ported stores.** `RedisStore`, `MemcachedStore`, `MongoDbStore`,
  `PdoStore`, `DoctrineDbalStore`, `DoctrineDbalPostgreSqlStore`,
  `PostgreSqlStore` and `ZookeeperStore` are not ported.
  `StoreFactory::create_store()` takes a DSN string only (no connection
  objects) and throws a `LogicException` that names the store class for
  the DSNs of these stores.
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
