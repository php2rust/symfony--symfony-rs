# Symfony Cache

Private workspace crate: a port of the in-memory part of `symfony/cache`
v8.1.10 (`385f37a9`), and of its `PhpArrayAdapter`. MIT; Symfony source copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `CacheItem`: key validation (`validateKey()` and its messages), `set()`, `expiresAt()`, `expiresAfter()` with seconds or a `DateInterval` (through the pool's clock), `tag()` with its messages, `getMetadata()`, `log()` | `CacheItem.php` | `tests/cache_item.rs`; `tests/php.rs` checks `DateInterval` lengths against PHP 8.4's recorded answers (`scripts/record.sh cache`) |
| `ArrayAdapter`: hits and misses, deferred saves, default and max lifetime, `maxItems` (least recently used first), deep copies of stored values (`storeSerialized`), `getValues()`, `clear($prefix)`, `withSubNamespace()`, `reset()`, `get()` through cache-contracts, `ClockInterface` | `Adapter/ArrayAdapter.php` | `tests/array_adapter.rs` (ArrayAdapterTest and its AdapterTestCase rows) |
| `NullAdapter`: every read misses, every write succeeds; taggable items | `Adapter/NullAdapter.php` | `tests/null_adapter.rs` |
| `PhpArrayAdapter`: `warmUp()` writes the PHP file upstream writes (values deduplicated by `hash('xxh128')`, `'N;'` for null, the `CachedValueInterface` class for the `'N;'` string, `tempnam()` and `rename()`), reads it back as data (`symfony-var-exporter`'s `php_file`; other PHP refused with its line and column), read-only stored keys over a fallback pool, `clear($prefix)` removes the file, `get()` through cache-contracts, upstream's messages | `Adapter/PhpArrayAdapter.php` | `tests/php_array_adapter_test.rs`: PhpArrayAdapterTest 5 of 9 that upstream runs; seven files and the values read back, and `hash('xxh128')`, against PHP 8.4.27 (`scripts/record.sh cache-php-array-adapter`) |
| `AdapterInterface`, `TagAwareAdapterInterface`, `PruneableInterface`, `ResettableInterface` | the interfaces | the adapters |
| `InvalidArgumentException`, `LogicException`, `CacheException`, `BadMethodCallException` with their PSR-6 and PSR-16 interfaces (`Exception::instance_of()`) | `Exception/` | the tests above |
| `dependency_injection` (feature `dependency-injection`): `CachePoolPass` (tag attributes applied to the pool's arguments, namespaces from the seed, `name` and class as PHP hashes them, chain adapters expanded into child pools, marshallers, early expiration, clearers, the `cache:pool:*` commands, upstream's messages; `getServiceProvider()`), `CachePoolClearerPass`, `CachePoolPrunerPass`, `CacheCollectorPass`; `PruneableInterface` and `TagAwareAdapterInterface` are asked of the container's class registry | `DependencyInjection/` | CachePoolPassTest (12 of 15), CachePoolClearerPassTest (1 of 1), CachePoolPrunerPassTest (4 of 4), CacheCollectorPassTest (2 of 2) |

Stored values are copied the way PHP 8.4's `DeepCloner` copies them
(php2rust-value's `deep_clone`): plain values and objects whose state is
PHP values copy; closures, resources and internal objects fail the save
the way PHP's `serialize()` does, logged as PHP logs it. Time comes from
php-value's clock, so ClockMock (`time-sensitive`) tests run with
`php_value::clock::mock()`.

`PhpArrayAdapter` writes no objects (`VarExporter` is ported for values
without them), so PhpArrayAdapterTest's `testStore` and
`testNotUnserializable` are pending; `testClearPrefix`,
`testClearPrefixWithUnderscore`, `testGetMetadata` and
PhpArrayAdapterWithFallbackTest need `FilesystemAdapter`.

Not ported yet: the other adapters (filesystem, PHP files, APCu, Redis,
Memcached, PDO, DBAL, chain, proxy, tag-aware), the PSR-16 `Psr16Cache`,
marshallers, the messenger integration. The three CachePoolPassTest
cases that build the adapters from a compiled container (or dump it with
`PhpDumper`) are pending.
