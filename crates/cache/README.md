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
| `AbstractAdapter`: ids under the namespace (`getId()`, with namespace versions when `enableVersioning()` is on), deferred items committed by lifetime (expired ones deleted), bulk then one-by-one retries with upstream's log messages, `clear($prefix)` (invalid prefix characters refused), `withSubNamespace()`, `reset()`, `get()` with the expiry and computation time stored as metadata and recursive `get()` calls neither wrapped nor saved, `createSystemCache()` (a `PhpFilesAdapter` in append-only mode: there is no APCu) | `Adapter/AbstractAdapter.php`, `Traits/AbstractAdapterTrait.php`, `Traits/ContractsTrait.php` | the PhpFilesAdapter tests below |
| `PhpFilesAdapter`: one PHP file per item under a hashed directory (`getFile()`), written atomically with its key on the first line, in the three shapes upstream writes (append-only or not, `'N;'` for null), read back as data (`php_file::Parser`), expiry, `prune()`, `clear($prefix)` by the files' keys, `self::$valuesCache` in append-only mode; values with objects as `\deepclone_from_array(...)` (symfony-var-exporter's `deep_clone`: `stdClass` and the classes that register there; another object's save fails) | `Adapter/PhpFilesAdapter.php`, `Traits/CachedValueInterface.php` | PhpFilesAdapterTest (14 of 15 that upstream runs, testDefaultLifeTime skipped upstream) and PhpFilesAdapterAppendOnlyTest (14 of 14); `tests/php_files_adapter_objects.rs` (objects in both modes, in a wrapper and in `PhpArrayAdapter`); `tests/php_files_adapter_recorded.rs`: the files 19 items give in both modes, byte for byte, against PHP 8.4.27 (`scripts/record.sh cache-php-files-adapter`) |
| `FilesystemCommonTrait` (shared by both file pools): the hashed directory (`getFile()`, `xxh128` of the class and id), atomic writes through a temporary file, `doClear()` and `doDelete()`, the not-writable error | `Traits/FilesystemCommonTrait.php` | the PhpFilesAdapter and FilesystemAdapter tests |
| `FilesystemAdapter`: one file per item (`expiresAt`, `rawurlencode(id)`, marshalled value on three lines), expired files removed on read, an id mismatch is a miss, `prune()`, default lifetime | `Adapter/FilesystemAdapter.php`, `Traits/FilesystemTrait.php` | `tests/filesystem_adapter_test.rs`: FilesystemAdapterTest 16 of 16 that upstream runs (the shared cases in `tests/adapter_test_case.rs`) |
| `DefaultMarshaller`: PHP `serialize()` format (php-value), closures and generators fail, `'b:0;'` and `'N;'`, upstream's `DomainException` and `RuntimeException` messages; an unknown class is `Class not found` (only `stdClass`, the value wrapper and `register_class()` classes are built); the igbinary option gives upstream's `CacheException` | `Marshaller/DefaultMarshaller.php`, `Marshaller/MarshallerInterface.php` | `tests/default_marshaller_test.rs`: DefaultMarshallerTest 4 of 9 (igbinary 4 n/a; `testNativeUnserializeInvalid` pending: php-value's `unserialize()` gives no error offset) |
| `TagAwareAdapter`: tags and their versions in the items' metadata, versions under `"$tag\1tags\1"` in the tags pool (the items pool by default), `invalidateTags()` deletes them, new tags get a `random_bytes(6)` version, known versions trusted for `knownTagVersionsTtl`, tags of pools written before 6.1 (`"\0tags\0$key"`), `clear($prefix)`, `withSubNamespace()` (sharing the known versions; upstream's `BadMethodCallException` for a pool without namespaces), `prune()`, `reset()`, `get()` through `ContractsTrait`. An item's metadata is shared by its copies, so `save()` updates the caller's item as PHP does | `Adapter/TagAwareAdapter.php`, `Traits/ContractsTrait.php` | `tests/tag_aware_adapter_test.rs`: TagAwareAdapterTest 34 of 34 that upstream runs (AdapterTestCase and TagAwareTestTrait cases in `tests/adapter_test_case.rs` and `tests/tag_aware_test_trait.rs`) |
| `ValueWrapper` (`"\xA9"`): `__serialize()`/`__unserialize()` of the expiry, computation time and tags, and `VarExporter::export()` of it as `\deepclone_from_array(...)` | `Traits/ValueWrapper.php` | 9 recorded wrappers (`scripts/record.sh cache-php-files-adapter`) |
| `AdapterInterface`, `TagAwareAdapterInterface`, `PruneableInterface`, `ResettableInterface` | the interfaces | the adapters |
| `InvalidArgumentException`, `LogicException`, `CacheException`, `BadMethodCallException` with their PSR-6 and PSR-16 interfaces (`Exception::instance_of()`) | `Exception/` | the tests above |
| `dependency_injection` (feature `dependency-injection`): `CachePoolPass` (tag attributes applied to the pool's arguments, namespaces from the seed, `name` and class as PHP hashes them, chain adapters expanded into child pools, marshallers, early expiration, clearers, the `cache:pool:*` commands, upstream's messages; `getServiceProvider()`), `CachePoolClearerPass`, `CachePoolPrunerPass`, `CacheCollectorPass`; `PruneableInterface` and `TagAwareAdapterInterface` are asked of the container's class registry; `register_classes()`: `AbstractAdapter::createSystemCache()` and the `PhpFilesAdapter` and `ArrayAdapter` constructors for a container (`ArrayAdapterObject`; a clock argument is refused with a `LogicException`), the pool as a PHP object (`clear()`, `prune()`, `reset()`, ...) | `DependencyInjection/` | CachePoolPassTest (12 of 15), CachePoolClearerPassTest (1 of 1), CachePoolPrunerPassTest (4 of 4), CacheCollectorPassTest (2 of 2) |

Stored values are copied the way PHP 8.4's `DeepCloner` copies them
(php2rust-value's `deep_clone`): plain values and objects whose state is
PHP values copy; closures, resources and internal objects fail the save
the way PHP's `serialize()` does, logged as PHP logs it. Time comes from
php-value's clock, so ClockMock (`time-sensitive`) tests run with
`php_value::clock::mock()`.

`PhpArrayAdapter` writes the objects symfony-var-exporter can describe
(`stdClass` and the classes registered with its `deep_clone`);
PhpArrayAdapterTest's `testStore` and `testNotUnserializable` are pending
(they store internal objects and closures); `testClearPrefix`,
`testClearPrefixWithUnderscore`, `testGetMetadata` and
PhpArrayAdapterWithFallbackTest (they use `FilesystemAdapter`) are not ported yet.

Not ported yet: the other adapters (APCu, Redis,
Memcached, PDO, DBAL, chain, proxy, the other tag-aware ones), the PSR-16 `Psr16Cache`,
the other marshallers, the messenger integration. The three CachePoolPassTest
cases that build the adapters from a compiled container (or dump it with
`PhpDumper`) are pending.
