# Symfony Cache

Private workspace crate: a port of the in-memory part of `symfony/cache`
v8.1.10 (`385f37a9`). MIT; Symfony source copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `CacheItem`: key validation (`validateKey()` and its messages), `set()`, `expiresAt()`, `expiresAfter()` with seconds or a `DateInterval` (through the pool's clock), `tag()` with its messages, `getMetadata()`, `log()` | `CacheItem.php` | `tests/cache_item.rs`; `tests/php.rs` checks `DateInterval` lengths against PHP 8.4's recorded answers (`scripts/record.sh cache`) |
| `ArrayAdapter`: hits and misses, deferred saves, default and max lifetime, `maxItems` (least recently used first), deep copies of stored values (`storeSerialized`), `getValues()`, `clear($prefix)`, `withSubNamespace()`, `reset()`, `get()` through cache-contracts, `ClockInterface` | `Adapter/ArrayAdapter.php` | `tests/array_adapter.rs` (ArrayAdapterTest and its AdapterTestCase rows) |
| `NullAdapter`: every read misses, every write succeeds; taggable items | `Adapter/NullAdapter.php` | `tests/null_adapter.rs` |
| `AdapterInterface`, `TagAwareAdapterInterface`, `PruneableInterface`, `ResettableInterface` | the interfaces | the adapters |
| `InvalidArgumentException`, `LogicException`, `CacheException`, `BadMethodCallException` with their PSR-6 and PSR-16 interfaces (`Exception::instance_of()`) | `Exception/` | the tests above |

Stored values are copied the way PHP 8.4's `DeepCloner` copies them
(php2rust-value's `deep_clone`): plain values and objects whose state is
PHP values copy; closures, resources and internal objects fail the save
the way PHP's `serialize()` does, logged as PHP logs it. Time comes from
php-value's clock, so ClockMock (`time-sensitive`) tests run with
`php_value::clock::mock()`.

Not ported yet: the other adapters (filesystem, PHP files, APCu, Redis,
Memcached, PDO, DBAL, chain, proxy, tag-aware), the PSR-16 `Psr16Cache`,
marshallers, the DI and messenger integration.
