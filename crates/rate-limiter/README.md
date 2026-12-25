# Symfony RateLimiter

Private workspace crate: a port of `symfony/rate-limiter` v8.1.14
(`f8bcb7db`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used: the PHP built-ins in `src/php.rs` and the
date arithmetic of php-date are written from PHP's documented and
observed behaviour. Unofficial, not affiliated with or endorsed by Symfony
or PHP.

```rust
use std::sync::Arc;

use php_value::php_array;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{LimiterInterface, RateLimiterFactory, RateLimiterFactoryInterface};

let factory = RateLimiterFactory::new(
    &php_array!["id" => "login", "policy" => "fixed_window", "limit" => 2, "interval" => "1 minute"],
    Arc::new(InMemoryStorage::new()),
)
.unwrap();
let limiter = factory.create(Some("127.0.0.1")).unwrap();
assert!(limiter.consume(2).unwrap().is_accepted());
assert!(!limiter.consume(1).unwrap().is_accepted());
```

| Contract | Source | Evidence |
|---|---|---|
| Fixed window (with debt carried to later windows, lowered and raised limits, changed intervals), calendar-aligned windows (`anchor_at`: successive periods, DST, month ends, future anchors, reservations across periods) | `Policy/FixedWindowLimiter.php`, `Policy/Window.php`, `Policy/CalendarAlignedWindow.php` | FixedWindowLimiterTest (45), WindowTest |
| Sliding window (fading hits of the previous window, reservations in the window where they fit) | `Policy/SlidingWindowLimiter.php`, `Policy/SlidingWindow.php` | SlidingWindowLimiterTest (23), SlidingWindowTest |
| Token bucket, `Rate` (`per_second()` .. `per_year()`, `fromString()`, `__toString()`), burst size capped at what serialization stores | `Policy/TokenBucketLimiter.php`, `Policy/TokenBucket.php`, `Policy/Rate.php` | TokenBucketLimiterTest, TokenBucketTest, RateTest |
| Compound limiters and factories, `NoLimiter`, `RateLimit`, `Reservation`, `wait()` | `CompoundLimiter.php`, `CompoundRateLimiterFactory.php`, `Policy/NoLimiter.php`, `RateLimit.php`, `Reservation.php` | CompoundLimiterTest, CompoundRateLimiterFactoryTest, RateLimitTest, NoLimiterTest |
| Factory options (OptionsResolver): `interval` as `modify('+...')` text, `rate`, `anchor_at` (UTC unless the text names a zone), PHP's messages | `RateLimiterFactory.php` | RateLimiterFactoryTest, LimiterTest |
| Storages: in memory (states serialized as PHP does, with their expiry) and PSR-6 (SHA-1 keys, `expiresAfter()`) | `Storage/*.php` | CacheStorageTest, the limiter tests |
| States' `__serialize()` / `__unserialize()` formats, including the BC format of `__sleep()` | `Policy/*.php` | the `testUnserialize*` tests, round trips |
| Exceptions and their classes (`Error::class`, `Error::is_a`) | `Exception/*.php` | the tests above |

All 142 upstream tests are ported (`time-sensitive` tests run on
php-value's mocked clock, as phpunit-bridge's `ClockMock` does).

## Differences

- **Lock arguments.** The optional `$lock` and `$lockFactory` constructor
  arguments are `with_lock()` and `with_lock_factory()`. Without them, as in
  PHP, calls on one limiter are not serialized against each other. They take
  the `LimiterLock` and `LimiterLockFactory` traits; symfony-lock implements
  them for its locks and its `LockFactory` with its feature `rate-limiter`.
- **State classes.** `unserialize()` reads back only the classes of a
  `StateClasses` registry (the four states of this package, and any a
  caller registers). Data that `__unserialize()` refuses, where PHP throws
  `BadMethodCallException`, reads back as no state; no `__toString()` of a
  payload object ever runs. `StateClasses::constructors()` gives the same
  classes to another `unserialize()` (a cache pool's marshaller).
- **Services.** `service_object`: `RateLimiterFactoryObject` and
  `StorageObject`, the factory and storage services as PHP objects (their
  constructors are FrameworkBundle's).
- **Dates.** Calendar windows need php-date's `add()`, `sub()` and
  `diff()`; texts or zones that php-date does not compute are an
  `Error::Date` (`DateError::Unsupported`), not a guess. Zone
  abbreviations in date texts (`01:30 EST`) are such texts.
