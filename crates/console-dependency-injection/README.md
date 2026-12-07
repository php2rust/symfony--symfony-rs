# Symfony Console: DependencyInjection

Private workspace crate: a port of the `DependencyInjection` namespace of
`symfony/console` v8.1.9 (`630e7419`), the compiler passes that register
commands and argument value resolvers in a container. MIT; Symfony source
and tests copyright Fabien Potencier. Unofficial, not affiliated with or
endorsed by Symfony.

Upstream ships these files inside symfony/console. They are a crate of
their own here because symfony-dependency-injection depends on
symfony-config, which depends on symfony-yaml, whose `lint:yaml` command
depends on symfony-console: Cargo refuses that cycle even through
optional dependencies.

The passes work on symfony-dependency-injection's `ContainerBuilder`,
which runs no PHP: a class is its class metadata, and `#[AsCommand]` is
read from the metadata's attribute arguments. `register_classes()`
declares `Command`, the passes and `#[AsCommand]` to a container's class
registry, as PHP's autoloader finds them.

| Contract | Source | Evidence |
|---|---|---|
| `AddConsoleCommandPass`: services tagged `console.command` (classes resolved from parameters) registered in `console.command_loader` (a `ContainerCommandLoader` over a service locator) and in the `console.command.ids` parameter; names from the tag or `#[AsCommand]`, aliases, hidden names (`\|name`), `%` escaped; `setName`/`setAliases`/`setHidden`/`setHelp`/`addUsage`/`setDescription` calls; `LazyCommand` definitions for described commands; invokable services and method-level commands wrapped in `Command` definitions with `Closure::fromCallable()` code; the class-level name prefixing method-level names; public aliases for private nameless commands; upstream's messages | `DependencyInjection/AddConsoleCommandPass.php` | AddConsoleCommandPassTest (11 of 21); 37 cases recorded from PHP (`scripts/record.sh console-di`) |
| `#[AsCommand]` instantiated from its attribute arguments (positional or named, scalars coerced, `TypeError` otherwise) | `Attribute/AsCommand.php` (constructor) | Recorded cases |
| `ConsoleArgumentValueResolverPass`: resolvers by priority, named and targeted resolvers in the service locator, `TraceableValueResolver` wrappers in debug with `debug.stopwatch` | `DependencyInjection/ConsoleArgumentValueResolverPass.php` | ConsoleArgumentValueResolverPassTest (2 of 2); 6 recorded cases |
| `RemoveEmptyCommandArgumentLocatorsPass`: empty argument locators removed from the command locator, through factories, with the compiler log | `DependencyInjection/RemoveEmptyCommandArgumentLocatorsPass.php` | RemoveEmptyCommandArgumentLocatorsPassTest (5 of 5); 4 recorded cases |

## Not ported yet

- `RegisterCommandArgumentLocatorsPass`.
- The ten AddConsoleCommandPassTest tests that get commands from the
  compiled container: `LazyCommand`, `ContainerCommandLoader` and
  `CommandTester` on container services are not ported. What the pass
  registers for each of their fixtures is in the recorded cases.
