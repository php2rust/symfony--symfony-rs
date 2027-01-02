<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Clock

A port of `symfony/clock` v8.2.3 (`edbe94a5`), as
installed by symfony/demo. MIT; Symfony source and tests copyright Fabien
Potencier. No PHP source code is used: the PHP date layer
(`php2rs_rustfony_clock::php`, now the php2rust-date crate of
[php2rust/compatibility-tools](https://github.com/php2rust/compatibility-tools)) is written from the PHP manual and from
recorded PHP answers. Unofficial, not
affiliated with or endorsed by Symfony or PHP.

```rust
use php2rs_rustfony_clock::{DatePoint, MockClock, php::DateTimeZone};

let clock = MockClock::new("2024-01-01 00:00:00", Some("Europe/Paris".into())).unwrap();
clock.sleep(1.5).unwrap();
assert_eq!(
    "2024-01-01 00:00:01.500000 Europe/Paris",
    clock.now().format("Y-m-d H:i:s.u e")
);

let utc = DateTimeZone::new("UTC").unwrap();
let date = DatePoint::new("2024-02-29 12:00", Some(&utc), None).unwrap();
assert_eq!("2025-03-01", date.modify("+1 year").unwrap().format("Y-m-d"));
assert!(DatePoint::new("Bad Date", None, None).is_err());
```

| Contract | Source | Evidence |
|---|---|---|
| `ClockInterface` (PSR-20 `now()`, `sleep()`, `withTimeZone()`) | `ClockInterface.php` | All tests below |
| `NativeClock`: system time in a zone (the default zone when none) | `NativeClock.php` | NativeClockTest (4) |
| `MonotonicClock`: a monotonic time (from `Instant`) shown in a zone | `MonotonicClock.php` | MonotonicClockTest (4) |
| `MockClock`: a frozen time; `sleep()` with PHP's `U.u` carry, `modify()`, the zone kept | `MockClock.php` | MockClockTest (8); oracle `sleep`, `mock_modify`, `mock_construct` |
| `Clock`: the global clock, a PSR-20 clock wrapped in `Clock`, a zone per instance | `Clock.php` | ClockTest (7), ClockBeforeClassTest (1) |
| `ClockAwareTrait`: a clock set once, the global clock when none | `ClockAwareTrait.php` | ClockAwareTraitTest (1) |
| `DatePoint`: the constructor (the clock's now as reference, `date_parse()`, midnight default, the DST fall-back hour), `createFromFormat()`, `createFromTimestamp()`, `modify()`, the setters, `setMicrosecond()` | `DatePoint.php` | DatePointTest (11); oracle `datepoint` (2,464), `setters` (264) |
| `now()` | `Resources/now.php` | ClockTest `testNowModifier`, `testInvalidNowModifier` |
| `ClockSensitiveTrait::mock_time()`, save and restore of the global clock | `Test/ClockSensitiveTrait.php` | ClockTest, DatePointTest |
| `object`: a clock as a PHP object (`now()`, `sleep()`, `withTimeZone()`) and `clock_of()`, which reads a clock service (a Rust clock or any object with `now()`); a `DatePoint` as a PHP object, with the methods of the `\DateTimeImmutable` object | Upstream: none | symfony-validator comparison services; FrameworkBundle SchedulerTest |
| PHP's `DateTimeImmutable` and `DateTimeZone` subset: identifiers, offsets and abbreviations; `format()` (all characters); `createFromFormat()` with its warnings and errors; `createFromTimestamp()`; `modify()`; gap and fold rules | php2rust-date (Upstream: none) | Oracle `timezones`, `parse`, `modify` (5,840), `format`, `from_format`, `timestamps` |
| Exception messages, e.g. `Failed to parse time string (Bad Date) at position 0 (B): The timezone could not be found in the database` | All | Upstream tests; oracle answers compare class and message |

Vectors: `scripts/record.sh clock` runs `oracle/recorders/clock.php` on
PHP 8.4.27 and writes `tests/data/php.json` (about 9,800 answers);
`tests/php.rs` replays them. The committed file was recorded in the
`php:8.4.27-cli-bookworm` image, the base image of the oracle.

## Differences

- `tests/php.rs` counts the cases that the port refuses: there are none in
  the recording. The dates are those of `php2rs_compatibility_tools::date`,
  which refuses a date outside the range of the timestamps.
- `MonotonicClock` tests use the real monotonic clock. Upstream replaces
  `hrtime()` with phpunit-bridge's `ClockMock`; the assertions are the same.
- `DatePoint::createFromMutable()` (PHP's mutable `\DateTime`), `add()` and
  `sub()` (`\DateInterval`) are not ported.
- Zone data comes from jiff's bundled tzdb 2026f, so answers do not change
  with the host. PHP uses its own bundled copy; zones whose rules changed
  between the two copies can differ.

## Rust shape

- `DatePoint` wraps a `php::DateTimeImmutable` and derefs to it. `==` and
  `<` compare instants.
- `ClockInterface` methods that throw in PHP return
  `Result<_, DateError>`. `DateError::class()` gives the PHP exception
  class.
- `SharedClock` is `Arc<dyn ClockInterface>`. `instanceof` is
  `clock.is::<MockClock>()`.
- The global clock is a process-wide `RwLock` (no `unsafe`). Tests that
  change it take `ClockSensitiveTrait::before_test()`, which runs them one
  at a time and restores the clock at the end.
- `int|float` arguments are `Seconds` and `Timestamp`;
  `\DateTimeZone|string` is `TimeZoneInput`.
