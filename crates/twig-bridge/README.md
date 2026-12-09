# Symfony TwigBridge

Private workspace crate: a port of `symfony/twig-bridge` v8.1.10
(`934f61e2`), grown one part at a time. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

The bridge runs on php2rust's Twig port,
[php2rust/twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs)
(package `php2rust-twig`, library `twig`), which compiles templates ahead
of time. A template that uses the bridge's filters and functions is
compiled with its extensions, and the generated code calls this crate
(`::symfony_twig_bridge::`).

| Contract | Source | Evidence |
|---|---|---|
| `UndefinedCallableHandler`: `onUndefinedFilter()` and `onUndefinedFunction()` for every name of upstream's tables and for unknown names: `false` (`None`), the `SyntaxError` naming the package to install (`symfony/twig-bundle` when the package is installed) or the option to enable under symfony/symfony, and webpack-encore-bundle's functions returning `''`. What PHP asks of the install, `FullStack` and Composer's installed packages, the caller gives (`Install`) | `UndefinedCallableHandler.php` | `handler_profiler.json`: every name, with the demo's packages and with `FullStack` |
| `ProfilerExtension`: Twig's `ProfilerExtension` (the profile tree, its node visitor named after this class) with a stopwatch event of category `template` for each template profile, stopped when it is left | `Extension/ProfilerExtension.php` | `handler_profiler.json`: an `enter()`/`leave()` series with and without a `Stopwatch` (profile tree, events, periods) |

The vectors come from PHP on the demo's install (`scripts/record.sh
twig-bridge-handler`). Upstream has no tests for these two classes.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `UndefinedCallableHandler`'s install checks | `class_exists(FullStack::class)` and `InstalledVersions::isInstalled()` at run time | The caller's `Install` | There is no Composer autoloader at run time; the converter reads the lock file at build time |
