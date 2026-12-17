# Symfony ErrorHandler

Private workspace crate: a port of `symfony/error-handler` v8.1.10
(`84c6d73f`). MIT; Symfony source, tests and assets (CSS, JavaScript,
SVG icons in `resources/`) copyright Fabien Potencier. No PHP source code
is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use php_value::Thrown;
use symfony_error_handler::error_renderer::html_error_renderer::Debug;
use symfony_error_handler::{ErrorRendererInterface, HtmlErrorRenderer};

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
| `error_renderer::var_dumper::install()`: symfony-var-dumper's `CliDumper` then makes a `new FileLinkFormatter()` for its source links, as upstream does when this package is installed | `Dumper/CliDumper.php` of symfony/var-dumper (its constructor) | var-dumper's CliDumperTest `testFileLinkFormat` |
| `HtmlErrorRenderer`: `render()` (page, `Content-Type`, `X-Debug-Exception` headers), the short page with debug off and the full page with debug on (exception chain, traces as HTML and text, arguments, file paths relative to the project, links, output content), `getBody()`, `getStylesheet()`, `isDebug()` | `ErrorRenderer/HtmlErrorRenderer.php`, `ErrorRenderer/ErrorRendererInterface.php`, `Resources/views/*.html.php`, `Resources/assets/` | HtmlErrorRendererTest; pages compared byte for byte with PHP's (`tests/data/html_renderer.json`, `scripts/record.sh error-handler-html-renderer`) |

## Differences

- A Rust error has no PHP file, line or stack trace (PLAN.md decision
  23). The [`Throwable`](src/throwable.rs) trait gives what an error has;
  `php_value::Thrown` gives its `file` and `line` properties. The
  `FlattenExceptionTest::testToString*` tests compare with PHP's own
  stack traces and are not applicable.
- Not ported: file excerpts in the full page (`highlight_file()` of PHP
  source; the code box is empty), the exception properties box
  (`createWithDataRepresentation()`), the logs tab (`$logger`),
  `getAndCleanOutputBuffer()`, `setTemplate()`, anonymous class names,
  `FileLinkFormatter` serialization and `generateUrlFormat()`.
- The full page's documentation link uses the pinned http-kernel version
  (8.1); PHP reads it from Composer.
- Not ported yet: `ErrorHandler`, `DebugClassLoader`, the error
  enhancers, `CliErrorRenderer`, `ErrorDumpCommand`.
  `SerializerErrorRenderer` is ported in symfony-framework-bundle
  (`serializer_error_renderer.rs`, with its tests), since it needs
  symfony-serializer. The FlattenException tests that throw http-kernel
  exceptions are in symfony-http-kernel's tests
  (`crates/http-kernel/tests/flatten_exception_test.rs`).
