<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony DebugBundle

Private workspace crate: a port of `symfony/debug-bundle` v8.2.0
(`87a86ad5`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

| Contract | Source | Evidence |
|---|---|---|
| `DumpDataCollectorPass`: `data_collector.dump` gets `request_stack` when `.virtual_request_stack` is not there, no request stack when the toolbar is off or not configured, and no runtime mode when `kernel.runtime_mode.web` is not set | `DependencyInjection/Compiler/DumpDataCollectorPass.php` | DumpDataCollectorPassTest |
| `DebugExtension`: the `debug` configuration (`max_items`, `min_depth`, `max_string_length`, `dump_destination`, `theme`), `services.php`, the cloner's `addCasters(ReflectionCaster::UNSET_CLOSURE_FILE_INFO)` call, and the dump server, connection and CLI dumper set from `dump_destination` (`tcp://` host, a stream, or none; the default of `%env(VAR_DUMPER_SERVER)%`) | `DependencyInjection/DebugExtension.php`, `DependencyInjection/Configuration.php`, `Resources/config/services.php` | DebugExtensionTest |
| `DebugBundle`: `build()` adds `DumpDataCollectorPass` (and gives the container the service constructors); `boot()` in debug mode sets a `dump()` handler that, on the first dump, gets `data_collector.dump` and `var_dumper.cloner` and sends every dump (with its label) to the collector. Known difference: the source file and line of a dump are the Rust handler's, not the PHP caller's | `DebugBundle.php` | `tests/data/boot.json` (`scripts/record.sh debug-bundle-boot`): passes, handler, dumps and their HTML with and without `max_string_length`/`max_items` |
| `ServerDumpPlaceholderCommand` (`server:dump`): the definition, help and description of var-dumper's `ServerDumpCommand`, and the warning on the error output with status 8 | `Command/ServerDumpPlaceholderCommand.php` | `tests/data/server_dump_placeholder.json` (`scripts/record.sh debug-bundle-server-dump-placeholder`) |
| Service constructors for the container: `DumpServer`, `Connection` and its context providers, `CliDumper` (`php://stdout`, `php://stderr` or a stream PHP's `fopen()` port opens), `DumpDataCollector`, `VarCloner` (`setMaxItems()`, `setMinDepth()`, `setMaxString()`, and `addCasters()` with `ReflectionCaster::unsetClosureFileInfo` only) | `src/services.rs` (not upstream) | DebugExtensionTest |
