# Symfony Monolog Bridge

Private workspace crate: a port of `symfony/monolog-bridge` v8.1.9
(`90747e82`) on [monolog-rs](https://github.com/php2rust/Seldaek--monolog-rs).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source code
is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use monolog::processor::ProcessorInterface;
use monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};
use php_value::PhpArray;
use symfony_monolog_bridge::processor::DebugProcessor;

let processor = DebugProcessor::new(None);
let record = LogRecord::new(
    JsonSerializableDateTimeImmutable::new(true, None),
    "app",
    Level::Error,
    "Something failed",
    PhpArray::new(),
);
processor.process(record).unwrap();
assert_eq!(processor.count_errors(None), 1);
```

| Contract | Source | Evidence |
|---|---|---|
| `ConsoleFormatter`: the record as console markup (format, date format, colors, multiline, level name format, empty context and extra left out), placeholders replaced with `<comment>` markup, context and extra dumped by the var-dumper, record fields escaped | `Formatter/ConsoleFormatter.php` | ConsoleFormatterTest |
| `VarDumperFormatter`: the record as an array, context and extra cloned as var-dumper `Data` | `Formatter/VarDumperFormatter.php` | compiles against the formatter interface (no upstream test) |
| `HttpCodeActivationStrategy`: the inner strategy, but no activation for an `HttpExceptionInterface` code excluded for the main request's path | `Handler/FingersCrossed/HttpCodeActivationStrategy.php` | HttpCodeActivationStrategyTest |
| `DebugProcessor`: records kept per request, logs and error counts (`DebugLoggerInterface`) | `Processor/DebugProcessor.php` | DebugProcessorTest |
| `ConsoleCommandProcessor`: the running command's name, arguments and options in `extra.command`, a stack for nested commands | `Processor/ConsoleCommandProcessor.php` | ConsoleCommandProcessorTest |
| `RouteProcessor`: controller, route and route parameters of each running request in `extra.requests` | `Processor/RouteProcessor.php` | RouteProcessorTest |
| `TokenProcessor`, `SwitchUserTokenProcessor` (on `AbstractTokenProcessor`): the token (or the impersonator's token) in `extra`, re-entrant calls skipped | `Processor/AbstractTokenProcessor.php`, `Processor/TokenProcessor.php`, `Processor/SwitchUserTokenProcessor.php` | TokenProcessorTest, SwitchUserTokenProcessorTest |
| `WebProcessor`: Monolog's web processor fed from the main request's server parameters and client IP | `Processor/WebProcessor.php` | WebProcessorTest |

## Differences

- Processors are called through `invoke()` (PHP `__invoke()`) or
  monolog-rs's `ProcessorInterface::process()`.
- `AbstractTokenProcessor` is a generic struct over a `TokenSource` (its
  abstract `getKey()` and `getToken()`); `TokenProcessor` and
  `SwitchUserTokenProcessor` are type aliases of it.
- `VarDumperFormatter::formatBatch()` keeps upstream's behaviour: it writes
  into the `LogRecord` array access, which throws a `LogicException`.
- The handlers (`ConsoleHandler`, `ChromePhpHandler`, `FirePHPHandler`,
  `MailerHandler`, `NotifierHandler`, `ElasticsearchLogstashHandler`,
  `ServerLogHandler`) and `ServerLogCommand` are not ported yet.
