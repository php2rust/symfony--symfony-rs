# Symfony DebugBundle

Private workspace crate: a port of `symfony/debug-bundle` v8.1.0
(`2da1f202`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

| Contract | Source | Evidence |
|---|---|---|
| `DumpDataCollectorPass`: `data_collector.dump` gets `request_stack` when `.virtual_request_stack` is not there, no request stack when the toolbar is off or not configured, and no runtime mode when `kernel.runtime_mode.web` is not set | `DependencyInjection/Compiler/DumpDataCollectorPass.php` | DumpDataCollectorPassTest |
