<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Semaphore

Private workspace crate: a port of `symfony/semaphore` v8.2.2 (`bb182dc9`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_semaphore::{Key, Semaphore, SemaphoreInterface, Store};
# #[derive(Debug, Default)]
# struct Memory(std::sync::Mutex<Vec<String>>);
# impl php2rs_rustfony_semaphore::PersistingStoreInterface for Memory {
#     fn save(&self, key: &Key, _: f64) -> php2rs_rustfony_semaphore::exception::Result<()> {
#         self.0.lock().unwrap().push(key.resource().to_owned());
#         Ok(())
#     }
#     fn delete(&self, _: &Key) -> php2rs_rustfony_semaphore::exception::Result<()> { Ok(()) }
#     fn exists(&self, _: &Key) -> php2rs_rustfony_semaphore::exception::Result<bool> { Ok(true) }
#     fn put_off_expiration(&self, _: &Key, _: f64) -> php2rs_rustfony_semaphore::exception::Result<()> { Ok(()) }
# }
let store: Store = Arc::new(Memory::default());
// At most 3 workers at the same time; this one takes 1 of the 3 slots.
let semaphore = Semaphore::with_defaults(Key::new("pdf-invoice", 3, 1).unwrap(), store);
assert!(semaphore.acquire().unwrap());
semaphore.release().unwrap();
```

| Contract | Source | Evidence |
|---|---|---|
| `Key`: resource, limit and weight (checked: limit and weight at least 1, weight at most the limit), state, lifetime (`reduceLifetime()` keeps the earliest expiry), `__serialize()` / `__unserialize()` (private-name payloads too), `UnserializableKeyException` with the owner of the state, a `\Stringable` resource refused before it is converted | `Key.php` | KeyTest |
| `Semaphore`: acquire, refresh (own or given TTL), release, the log messages, auto-release when dropped (`__destruct()`), store failures as `RuntimeException`; `SemaphoreFactory` | `Semaphore.php`, `SemaphoreInterface.php`, `SemaphoreFactory.php` | SemaphoreTest, SemaphoreFactoryTest |
| `LockStore` (feature `lock`): one symfony/lock lock per slot (`<resource>_<index>`, from a random start point), `weight` locks per key, slots lost or expired released, refresh and release of every lock (the first `LockReleasingException` reported after all are tried), partial acquisitions rolled back | `Store/LockStore.php` | LockStoreTest (21 of 21) |
| `RedisStore` (feature `redis`): two sorted sets per resource (`{resource}:weight`, `{resource}:time`), upstream's Lua scripts byte for byte (`EVALSHA`, `SCRIPT LOAD` after `NOSCRIPT`), error replies as `SemaphoreStorageException`; over symfony/cache's `\Redis`, `RedisProxy`, `\RedisArray`, `\RedisCluster` and Predis clients | `Store/RedisStore.php` | RedisStoreTest, RedisArrayStoreTest, RedisClusterStoreTest, PredisStoreTest, PredisStoreWithoutExceptionsTest (13 of 14) |
| `StoreFactory::createStore()`: a `LockFactory`, a Redis connection object or a Redis DSN (through symfony/cache's `createConnection()`, lazy); the DSN never appears in an error | `Store/StoreFactory.php` | StoreFactoryTest |
| `SemaphoreKeyNormalizer` (feature `serializer`): the field checks and `NotNormalizableValueException` | `Serializer/SemaphoreKeyNormalizer.php` | SemaphoreKeyNormalizerTest |
| Exceptions and their classes (`Exception::is_a`) | `Exception/*.php` | the tests above |
| `SemaphoreBundle` and its `Resources/config/semaphore.php` (feature `dependency-injection`), with `SemaphoreFactory` (`setLogger()`) and `StoreFactory::createStore()` for a DSN or a `LockFactory` service; `shutdown()` closes the stores' connections | `SemaphoreBundle.php` | SemaphoreBundleTest, SemaphoreBundleExtensionTest, ConfigurationTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

Not ported: Relay (`RelayStoreTest`, `RelayClusterStoreTest`; as in
symfony/cache and symfony/lock).
