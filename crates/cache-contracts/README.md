<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Cache Contracts

Private workspace crate: a port of `symfony/cache-contracts` v3.8.1
(`af26a912`). MIT; Symfony source copyright Fabien Potencier. Unofficial,
not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `ItemInterface`: a psr-cache item with `tag()` (a string, `\Stringable` or array of them, as a php-value `Value`) and `getMetadata()`; the `METADATA_*` keys and `RESERVED_CHARACTERS` | `ItemInterface.php` | symfony-cache's `CacheItem` |
| `CacheInterface::get(key, callback, beta, &metadata)` and `delete(key)`; a callback (`CallbackInterface`) is a closure taking the item and the `$save` flag | `CacheInterface.php`, `CallbackInterface.php` | `tests/main.rs`; symfony-cache's pools |
| `TagAwareCacheInterface::invalidateTags()`, `NamespacedPoolInterface::withSubNamespace()` | `TagAwareCacheInterface.php`, `NamespacedPoolInterface.php` | symfony-cache's pools |
| `CacheTrait`'s `get()` for any PSR-6 pool (`do_get()`): the negative-`$beta` error with its message, recomputing a miss or for `beta = INF`, probabilistic early expiration from the `expiry` and `ctime` metadata (resetting the expiry, logging at `info`), `$save` | `CacheTrait.php` | `tests/main.rs` |

The package has no PHPUnit tests upstream. `do_get()` takes the class name
for the error message (`static::class`) and needs items with metadata
(`ItemInterface`); a PSR-6 item without it has no metadata in PHP, so it
is never recomputed early. `random_int()` reads the OS random source
(getrandom).
