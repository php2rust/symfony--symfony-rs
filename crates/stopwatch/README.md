<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Stopwatch

A port of `symfony/stopwatch` v8.2.0 (`b9fd34ed`),
as installed by symfony/demo. MIT; Symfony source and tests copyright
Fabien Potencier. No PHP source code is used: the PHP built-ins in
`src/php.rs` are written from PHP's observed behaviour. Unofficial, not
affiliated with or endorsed by Symfony or PHP.

```rust
use php2rs_rustfony_stopwatch::Stopwatch;

let stopwatch = Stopwatch::new(false);
stopwatch.open_section(None).unwrap();
stopwatch.start("render", Some("template"));
let event = stopwatch.stop("render").unwrap();
stopwatch.stop_section("request").unwrap();
assert_eq!(event.get_category(), "template");
assert_eq!(stopwatch.get_section_events("request").len(), 2); // + __section__
```

| Contract | Source | Evidence |
|---|---|---|
| Events by name and category (`default` when none), started, stopped and lapped; `is_started`, `get_event` | `Stopwatch.php`, `Section.php` | StopwatchTest (18) |
| Sections: open, re-open by id at the same level, stop by id; `__section__` and `__section__.child` events; events in first-started order, sections in first-stopped order | `Stopwatch.php`, `Section.php` | StopwatchTest; oracle vectors |
| `StopwatchSubclass` (`with_subclass()`): the `isStarted()` and `stop()` a PHP subclass or a PHPUnit mock overrides; `stopSection()` calls `stop()` through it, as PHP's `$this->stop()` does | `Stopwatch.php` | http-kernel TraceableEventDispatcherTest (mocked `isStarted()` and `stop()`, 3 calls of `stop()` for one request) |
| Periods, overlapping starts, duration including running periods, start/end times, `ensureStopped` | `StopwatchEvent.php` | StopwatchEventTest (16), on a mocked clock as upstream |
| Times rounded with PHP's `round($t, 1)`; `int` milliseconds by default, `float` with more precision (`int|float` kept as `Number`) | `StopwatchEvent.php`, `StopwatchPeriod.php` | StopwatchPeriodTest (3 providers); `round()` vectors (see Differences) |
| `category/name: 0.00 MiB - 0 ms` and `0.00 MiB - 0 ms` strings: PHP's `%.2F` (ties to even) and `%d` (truncating, wrapping) | `StopwatchEvent.php`, `StopwatchPeriod.php` | `testHumanRepresentation`; `%d`/`%.2F`/`(int)` vectors |
| `\LogicException` messages, e.g. `Event "x" is not started.` (also from `stopSection()` on a new stopwatch) | `Section.php`, `StopwatchEvent.php`, `Stopwatch.php` | Oracle vectors |

Vectors: `scripts/record.sh stopwatch` runs `oracle/recorders/stopwatch.php`
on PHP 8.4.27 and writes `tests/data/php.json` (a fixed seed, so it
re-records byte for byte); `tests/php.rs` checks them.

## Differences

- `round($t, 1)` matches PHP 8.4 for `|t| < 2^52 / 10` (about 4.5e14 ms,
  year 16,000 as a timestamp): 171,025 values checked, of which 122 above
  the bound differ. Above it PHP's answers depend on the order of its
  internal double arithmetic, which this port does not copy (no PHP source
  code is used). The committed vectors check exact equality below the
  bound.

## Rust shape

- Events and sections are shared handles, as PHP objects are: `start()`
  returns the same event `get_event()` does (`same()` is `===`; `==`
  compares contents, like `assertEquals`). Everything is `Send + Sync`.
- `microtime(true)` and `memory_get_usage(true)` come from a `Host`.
  `SystemHost` uses the system clock and reports **memory as 0**: Rust has
  no figure like PHP's. A host can supply one (e.g. from a counting global
  allocator); tests use a mocked clock, like phpunit-bridge's ClockMock.
- Arrays keyed by name are `Vec<(String, _)>` in PHP order.
- `reset()` is ServiceContracts' `ResetInterface`, not ported yet.
