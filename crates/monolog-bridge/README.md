<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Monolog Bridge

Private workspace crate: a port of `symfony/monolog-bridge` v8.2.3
(`dba559df`) on [monolog-rs](https://github.com/php2rust/Seldaek--monolog-rs).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source code
is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use monolog::processor::ProcessorInterface;
use monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_monolog_bridge::processor::DebugProcessor;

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
| `ConsoleHandler`: the level from the output's verbosity (default or own map, silent output), records written as `ConsoleFormatter` markup at the output's verbosity, the output taken from `console.command` (its error output) and closed at the outermost `console.terminate` (nested commands kept), interactive-only mode that stops bubbling, the channels of `SYMFONY_CONSOLE_LOG_CHANNELS` (read when a command runs) | `Handler/ConsoleHandler.php` | ConsoleHandlerTest |
| `ChromePhpHandler`, `FirePHPHandler`: Monolog's headers kept and added to the main response on `kernel.response`, only when the request's user agent (or `X-FirePHP-Version`) accepts them | `Handler/ChromePhpHandler.php`, `Handler/FirePHPHandler.php` | ChromePhpHandlerTest, FirePHPHandlerTest |
| `ElasticsearchLogstashHandler`: records sent as one `_bulk` request (index header with `_type` before Elasticsearch 7), `LogstashFormatter` by default, responses checked without blocking and at the end | `Handler/ElasticsearchLogstashHandler.php` | ElasticsearchLogstashHandlerTest |
| `MailerHandler`: an e-mail from a template or a callback (built lazily), the subject from the highest record (truncated with `[...]`, max length checks), HTML or text body by formatter | `Handler/MailerHandler.php` | MailerHandlerTest |
| `NotifierHandler`: a notification from the record (or its exception), importance from the level, sent to the admin recipients | `Handler/NotifierHandler.php` | NotifierHandlerTest |
| `ServerLogHandler`: records serialized and base64-encoded to a `tcp://` log server, `VarDumperFormatter` by default, a `log_id` from the context's uuid | `Handler/ServerLogHandler.php` | ServerLogHandlerTest |
| `ServerLogCommand` (`server:log`): a `tcp://` log server that shows each client's records with a `ConsoleHandler` and `ConsoleFormatter` (`--format`, `--date-format`, `--filter` with ExpressionLanguage, a colour per client or `log_id`) | `Command/ServerLogCommand.php` | `tests/server_log_command_test.rs` (recorded by `scripts/record.sh monolog-server-log-command`) |

## Differences

- Processors are called through `invoke()` (PHP `__invoke()`) or
  monolog-rs's `ProcessorInterface::process()`.
- `AbstractTokenProcessor` is a generic struct over a `TokenSource` (its
  abstract `getKey()` and `getToken()`); `TokenProcessor` and
  `SwitchUserTokenProcessor` are type aliases of it.
- `VarDumperFormatter::formatBatch()` keeps upstream's behaviour: it writes
  into the `LogRecord` array access, which throws a `LogicException`.
- `ConsoleHandler` keeps the output of a `console.command` event only when
  the event shares it (`EventOutput::shared()`); the console
  `Application` dispatches events that record their output, so there the
  handler gets no output unless `set_output()` gives one. The input's
  interactivity is read when the input is set (`set_input()`), not at
  each record.
- `ChromePhpHandler` and `FirePHPHandler` give Monolog's base handler a
  `WebRequest` that keeps the headers until `on_kernel_response()`; the
  "headers accepted" state is a static per handler class, reset with
  `reset_static()`.
- `ServerLogHandler` supports `tcp://` hosts only. PHP connects
  asynchronously and persistently (`STREAM_CLIENT_ASYNC_CONNECT`,
  `STREAM_CLIENT_PERSISTENT`); this port connects with a blocking
  100 ms timeout, one connection per handler.
- `ServerLogCommand` (no upstream test) numbers its clients from 1 in
  the order they connect, where PHP uses the client stream's resource id
  (the colour of a record without a `log_id`). It serves `tcp://` hosts
  only; `stop_after()` (Rust only) returns once that many clients have
  left. The filter sees the record date as a
  `Monolog\JsonSerializableDateTimeImmutable`.
