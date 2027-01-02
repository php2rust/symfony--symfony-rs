<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Console: DependencyInjection

Private workspace crate: a port of the `DependencyInjection` namespace of
`symfony/console` v8.2.3 (`e118ac57`), the compiler passes that register
commands, their arguments' service locators and argument value resolvers
in a container, and `ConsoleBundle` with its `Resources/config/console.php`.
MIT; Symfony source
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
declares `Command` (with its constructor, for the command a container
makes of an invokable service), the passes and `#[AsCommand]` to a
container's class registry, as PHP's autoloader finds them.

| Contract | Source | Evidence |
|---|---|---|
| `AddConsoleCommandPass`: services tagged `console.command` (classes resolved from parameters) registered in `console.command_loader` (a `ContainerCommandLoader` over a service locator) and in the `console.command.ids` parameter; names from the tag or `#[AsCommand]`, aliases, hidden names (`\|name`), `%` escaped; `setName`/`setAliases`/`setHidden`/`setHelp`/`addUsage`/`setDescription` calls; `LazyCommand` definitions for described commands; invokable services and method-level commands wrapped in `Command` definitions with `Closure::fromCallable()` code; the class-level name prefixing method-level names; public aliases for private nameless commands; upstream's messages | `DependencyInjection/AddConsoleCommandPass.php` | AddConsoleCommandPassTest (21 of 21; the 10 that get commands from the container in tests/add_console_command_pass_services.rs); 37 cases recorded from PHP (`scripts/record.sh console-di`) |
| `#[AsCommand]` instantiated from its attribute arguments (positional or named, scalars coerced, `TypeError` otherwise) | `Attribute/AsCommand.php` (constructor) | Recorded cases |
| `ConsoleArgumentValueResolverPass`: resolvers by priority, named and targeted resolvers in the service locator, `TraceableValueResolver` wrappers in debug with `debug.stopwatch` | `DependencyInjection/ConsoleArgumentValueResolverPass.php` | ConsoleArgumentValueResolverPassTest (3 of 3); 6 recorded cases |
| `RegisterCommandArgumentLocatorsPass`: per command name (the `console.command` tags with a `command`, each method's parameters), a service locator of the arguments' services in `console.argument_resolver.service`; `console.command.service_arguments` tags (`argument`/`id`, `?id` optional, a bare tag turning autowiring on) with upstream's messages; bindings (`Type $name`, `$name`, `Type`, parents' included) marked used; `#[Autowire]` services, values (`.value.*` services) and `#[AutowireCallable]` closures; `#[Target]` names; console's input/output, enum and builtin types skipped; `.errored.*` services for missing classes | `DependencyInjection/RegisterCommandArgumentLocatorsPass.php` | RegisterCommandArgumentLocatorsPassTest (15 of 15); 28 cases recorded from PHP (`scripts/record.sh console-di-locators`) |
| `ConsoleBundle`: requires `ServicesBundle`; adds `AddEventAliasesPass` (`ConsoleEvents::ALIASES`, the no-preload events) when the class registry knows it, then the four console passes in upstream's order and types; loads `Resources/config/console.php` (the error listener, dotenv's debug command, the argument resolver and its nine value resolvers) through an embedded `vendor://symfony/console` file; autoconfigures `Command` and `ValueResolverInterface`, `#[AsCommand]` on classes and methods and `#[AsTargetedValueResolver]`; removes the debug command and the error listener when symfony/dotenv or symfony/event-dispatcher is missing | `ConsoleBundle.php`, `Resources/config/console.php` | Recorded from PHP (`scripts/record.sh console-bundle`): passes, definitions, autoconfiguration and attribute autoconfigurators for debug on and off, and the tags 7 fixture classes get |
| `services`: the run-time constructors of `console.argument_resolver` (built from its iterated value resolvers and its named-resolver locator at the first `getArguments()`) and of the backed-enum, builtin-type, date-time (the `clock` service), service (the commands' locator), default and variadic value resolvers; the map-input resolver (its validator through `map_input_value_resolver()`'s `validator_of`); the Uid and input-file resolvers are stand-ins that resolve nothing (not ported). `register_classes()` declares them | `Resources/config/console.php` | FrameworkBundle's RunCommandTest (4 of 4): `runCommand()` resolves an invokable command's `#[Autowire]`, `#[Target]` and autowired services and its `#[Argument]` |
| `RemoveEmptyCommandArgumentLocatorsPass`: empty argument locators removed from the command locator, through factories, with the compiler log | `DependencyInjection/RemoveEmptyCommandArgumentLocatorsPass.php` | RemoveEmptyCommandArgumentLocatorsPassTest (5 of 5); 4 recorded cases |
| An `Application` with a container (`SymfonyContainer`; console's `PsrContainer` for any PSR-11 container): `registerContainerServices()` sets `event_dispatcher`, `console.argument_resolver` and `console.command_loader` and adds the eager commands of `console.command.ids` (not those in `console.lazy_command.ids`); `getLongVersion()` with `kernel.environment` and `kernel.debug`; `reset()` resets `services_resetter`. The run-time constructor of `FactoryCommandLoader` (closures) | `Application.php` (`$container`), `CommandLoader/FactoryCommandLoader.php` | ApplicationTest (7 container tests, in tests/application_container.rs) |
| An `Application` as a container service (`application_object`): `new Application($name, $version, $container)` and the `setAutoExit()`, `setDispatcher()` and `addCommand()` method calls; `application_of()` gives the application back. `ErrorListener::getSubscribedEvents()` as class metadata, for `RegisterListenersPass` | `Application.php`, `EventListener/ErrorListener.php` | ConsoleBundleTest (7 of 7: a booted kernel with `ConsoleBundle`), ConsoleEventsTest (1 of 1), RegisterCommandArgumentLocatorsPassTest's testProcessTargetedArgumentIsAutowired |
