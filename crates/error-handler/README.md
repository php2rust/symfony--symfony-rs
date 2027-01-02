<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony ErrorHandler

Private workspace crate: a port of `symfony/error-handler` v8.2.3
(`4e5cfd4c`). MIT; Symfony source, tests and assets (CSS, JavaScript,
SVG icons in `resources/`) copyright Fabien Potencier. No PHP source code
is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_error_handler::error_renderer::html_error_renderer::Debug;
use php2rs_rustfony_error_handler::{ErrorRendererInterface, HtmlErrorRenderer};

let error = Thrown::new("RuntimeException", "Foo", 0);
let page = HtmlErrorRenderer::new(Debug::Bool(false)).render(&error).unwrap();
assert_eq!(500, page.get_status_code());
assert!(page.get_as_string().as_bytes().starts_with(b"<!DOCTYPE html>"));
```

| Contract | Source | Evidence |
|---|---|---|
| `FlattenException`: `createFromThrowable()` (message, code, class, file, line, status code from `HttpExceptionInterface` or 400 for `RequestExceptionInterface`, else 500, status text, merged headers, previous chain), `toArray()`, `getAllPrevious()`, `setTrace()` with `flattenArgs()`, `getAsString()`, the getters and setters, `new FlattenException()` (`new()`), and writes of the private `trace` and `traceAsString` as `ReflectionProperty::setValue()` does them (`set_raw_trace()`, `set_trace_as_string()`) | `Exception/FlattenException.php` | FlattenExceptionTest (3 tests in symfony-http-kernel); own test of `flattenArgs()`; a PHP object (`getMessage()` and the other getters) for controllers, with `(array)`'s private properties and their declarations (var-dumper ExceptionCasterTest `testFlattenException`) |
| `SilencedErrorContext`: the severity, file, line, trace and public `count`, `jsonSerialize()`, the getters as PHP methods, its properties in PHP's order (`count`, then the private ones) and their declarations | `Exception/SilencedErrorContext.php` | http-kernel LoggerDataCollectorTest (`Deprecations.log` entries, silenced errors) |
| `FileLinkFormatter`: IDE names, raw formats, `&guest>host` path mappings, `SYMFONY_IDE`, the request-based format | `ErrorRenderer/FileLinkFormatter.php` | FileLinkFormatterTest; recorded links (`tests/data/html_renderer.json`) |
| `engine`: PHP's error functions for one thread (`set_error_handler()` / `restore_error_handler()` stacks, `set_exception_handler()`, `error_reporting()`, `@` (`silence()`), `trigger_error()`, `error_get_last()`, `log_errors`, `error_log`, `error_log()`), the class table that `class_exists()`, `get_parent_class()`, `get_class_methods()` and `is_a()` read, defined functions, Composer `ClassLoader` (class map, PSR-4 and PSR-0 lookup), `spl_autoload_register()` / `spl_autoload_functions()` / `spl_autoload_call()`, `class_alias()`, `class_implements()`, `class_uses()`, methods, constants and properties with their doc comments | PHP's engine (no PHP source used) | the ErrorHandler, enhancer and DebugClassLoader tests |
| `ErrorHandler`: `register()` (with and without `replace`), `call()`, loggers (`setDefaultLogger()`, `setLoggers()` with bootstrapping flush), `throwAt()`, `scopeAt()`, `traceAt()`, `screamAt()`, `handleError()` (silenced errors cache, deprecations, `\ErrorException` thrown at the throw level), `handleException()` (logging, enhancement, handler chain, `renderException()` with the `PHP Fatal error:  Uncaught` error log line), `handleFatalError()` (`OutOfMemoryError`, `MaxExecutionTimeError`), the exit code | `ErrorHandler.php` | ErrorHandlerTest (37 of 43 tests) |
| `BufferingLogger`: records until `cleanLogs()`; the rest go to `error_log()` on drop, dated, placeholders replaced | `BufferingLogger.php` | ErrorHandlerTest (bootstrapping logger) |
| `error`: `FatalError` (trace without arguments, `getError()` without `trace`), `OutOfMemoryError`, `MaxExecutionTimeError`, `ClassNotFoundError`, `UndefinedFunctionError`, `UndefinedMethodError`, `ThrowableUtils::getSeverity()`, `(string)` and `getTraceAsString()` | `Error/*.php`, `ThrowableUtils.php` | FatalErrorTest |
| Error enhancers: class not found (candidates from the Composer loaders' PSR-0 and PSR-4 directories), undefined function, undefined method (`levenshtein()`) | `ErrorEnhancer/*.php` | ClassNotFoundErrorEnhancerTest, UndefinedFunctionErrorEnhancerTest, UndefinedMethodErrorEnhancerTest |
| `CliErrorRenderer`: the exception dumped by var-dumper's `CliDumper`, without colors, with its own properties and the Composer hints of the Symfony CLI; also an `ErrorRendererInterface` (any `\Throwable`: the flattened exception keeps an HTTP exception's status and headers) | `ErrorRenderer/CliErrorRenderer.php` | ErrorHandlerTest (render exception in the CLI), CliErrorRendererTest |
| `ErrorDumpCommand` (`error:dump`): the pages of the given status codes (all from 400 by default), `--force`, the confirmation to remove an existing directory, the completion of `path` | `Command/ErrorDumpCommand.php` | ErrorDumpCommandTest |
| `DebugClassLoader`: `enable()` / `disable()` (wraps each autoloader, with namespace remappings), `findFile()`, `loadClass()`, `checkClass()` (case check of the file and class names), `checkAnnotations()` (`@final`, `@internal`, `@deprecated` classes, interfaces, traits and methods, `@method` declarations, `@return` types that a parent or interface declares and the child does not, tentative return types of PHP's internal methods, `@param` names, attributes that resolve to a missing class in or below the namespace they are used in, `SYMFONY_PATCH_TYPE_DECLARATIONS` `deprecations` and `php` settings), the vendor cache | `DebugClassLoader.php`, `Internal/TentativeTypes.php` | DebugClassLoaderTest (41 tests); the upstream fixtures are parsed with mago-syntax and declared in the class table (`tests/php_declarations.rs`) |
| `Debug::enable()`: error level, `DebugClassLoader::enable()` and an `ErrorHandler` with a `BufferingLogger` | `Debug.php` | none upstream; symfony-runtime `SymfonyErrorHandler` does the same with debug on |
| `error_renderer::var_dumper::install()`: symfony-var-dumper's `CliDumper` then makes a `new FileLinkFormatter()` for its source links, as upstream does when this package is installed | `Dumper/CliDumper.php` of symfony/var-dumper (its constructor) | var-dumper's CliDumperTest `testFileLinkFormat` |
| `HtmlErrorRenderer`: `render()` (page, `Content-Type`, `X-Debug-Exception` headers), the short page with debug off and the full page with debug on (exception chain, traces as HTML and text, arguments, file excerpts with the `trace-code-*` classes, the properties of the exception, file paths relative to the project, links, output content), `getBody()`, `getStylesheet()`, `getJavaScript()`, `isDebug()`, `setNonce()` (strings or closures) for a Content Security Policy, Composer hints with the Symfony CLI (`SYMFONY_CLI_BINARY_NAME`) | `ErrorRenderer/HtmlErrorRenderer.php`, `ErrorRenderer/ErrorRendererInterface.php`, `Resources/views/*.html.php`, `Resources/assets/` | HtmlErrorRendererTest; pages compared byte for byte with PHP's (`tests/data/html_renderer.json`, `scripts/record.sh error-handler-html-renderer`) |
| `HtmlErrorRenderer` logs (`$logger` as a debug logger, the `DebugLogger` trait here): record levels, channels, deprecation severities of `ErrorException` and `SilencedErrorContext`, `{placeholder}` messages, JSON context | `Resources/views/logs.html.php`, `ErrorRenderer/HtmlErrorRenderer.php` | the logs section compared byte for byte with PHP's (`tests/data/logs_view.json`, `scripts/record.sh error-handler-logs-view`) |

## Differences

- A Rust error has no PHP file, line or stack trace (PLAN.md decision
  23). The [`Throwable`](src/throwable.rs) trait gives what an error has;
  `php2rs_compatibility_tools::value::Thrown` gives its `file` and `line` properties. The
  `FlattenExceptionTest::testToString*` tests compare with PHP's own
  stack traces and are not applicable.
- An error says its own properties and the file of its class
  (`Throwable::own_properties()` and `class_file()`); `Thrown` has its
  properties and no class file. Without properties the box is absent, and
  without a class file it is closed (PHP opens it for a class outside
  `vendor/`).
- `php_highlight` writes the markup of `highlight_file()` with the default
  classes; there are no `highlight.*` settings.
- Not ported: `getAndCleanOutputBuffer()`, `setTemplate()`, anonymous class names,
  `FileLinkFormatter` serialization and `generateUrlFormat()`.
- The full page's documentation link uses the pinned http-kernel version
  (8.1); PHP reads it from Composer.
- PHP's error functions and class table are the per-thread `engine`
  (each test thread has its own handlers, as PHPUnit restores them). An
  error a Rust function raises has the place of its call
  (`#[track_caller]`); a backtrace has the handler frame and that place
  only. The class-not-found enhancer does not `require_once` the files
  it finds: a candidate counts when its class is declared in the class
  table. `ErrorDumpCommand` renders an `HttpException` of
  [`HttpStatusException`](src/command/error_dump_command.rs) (this crate
  cannot depend on symfony-http-kernel).
- Not applicable (PHP code at run time): `testNotice`,
  `testCallErrorExceptionInfo`, `testHandleTriggerDeprecation` (PHP stack
  frames), `testAssertQuietEval` (`assert()`), the two tests with
  exceptions of anonymous or `__toString()`-overriding PHP classes, and
  `testCannotRedeclareClass` (`require_once`, case-insensitive file
  systems only).
- `DebugClassLoader` reads the class table, not PHP files: an autoloader
  "includes" a file through the
  [`engine`](src/engine.rs)'s include handler (the tests declare the
  upstream fixture classes there). Source patching
  (`SYMFONY_PATCH_TYPE_DECLARATIONS` with `force`), `darwinRealpath()`
  and the "same vendor" `@method` notices for `Symfony\*` classes are
  not ported; see [`debug_class_loader.rs`](src/debug_class_loader.rs).
  `testFileCaseMismatch` is not applicable (case-insensitive file
  systems only; upstream skips it on Linux).
  `SerializerErrorRenderer` is ported in symfony-framework-bundle
  (`serializer_error_renderer.rs`, with its tests), since it needs
  symfony-serializer. The FlattenException tests that throw http-kernel
  exceptions are in symfony-http-kernel's tests
  (`crates/http-kernel/tests/flatten_exception_test.rs`).
