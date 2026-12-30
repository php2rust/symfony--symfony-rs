<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony DI emitter

Private workspace crate (`php2rs-rustfony-di-emitter`): the build-time emitter that
turns a compiled Symfony service graph into a Rust container, for
`build.rs`. It is the part of PLAN.md's M3 that replaces `PhpDumper`, and
it ports no PHP file. It grew from the November 24 DI trial's compiler
([docs/milestones/m3-di-trial.md](../../docs/milestones/m3-di-trial.md)).
MIT. Unofficial, not affiliated with or endorsed by Symfony.

```rust,ignore
use php2rs_rustfony_di_emitter::{compile, Config, DumperParameters, Graph};

// container: a compiled symfony_dependency_injection::ContainerBuilder
let graph = Graph::from_container_builder(&container, &DumperParameters::from_seed(b"app"))?;
let output = compile(&graph, &Config { request_scoped_tags: vec!["kernel.reset".into()], ..Config::default() })?;
std::fs::write(out_dir.join("container.rs"), output.code)?;
```

## Inputs

- `Graph::from_container_builder(&ContainerBuilder, &DumperParameters)`
  reads a **compiled** `ContainerBuilder` of `php2rs-rustfony-dependency-injection`
  directly: definitions, aliases, the parameter bag and the argument
  objects. This is the M3 path: loaders and compiler passes run in Rust.
- `Graph::from_xml(&[u8], &DumperParameters)` reads `XmlDumper`'s file of a
  container compiled by PHP (`spikes/di-trial/demo` until the bundles are
  ported). `compile_xml()` does both steps for such a file.

Both give the same `Graph` for the same container (graphs compare equal
whatever their refusal locations). `DumperParameters` are
`container.build_hash` and `container.build_id`, which `PhpDumper` adds and
arguments may name; they come from a seed the caller chooses.

The emitted code still builds the DI trial's placeholders
(`spikes/di-trial/runtime`, `di-trial-runtime`): a recorded `Instance` per
service where the real container will call each ported class's
constructor.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| A compiled `ContainerBuilder` is read as `XmlDumper` writes it and the XML reader reads it back: the same definitions (inline ones numbered in dump order), aliases (the end of each alias chain), parameters and arguments; env placeholders as `%env(NAME)%`; `%%`, `%env()%` and `%name%` in strings as `PhpDumper::export()` reads them | `Dumper/XmlDumper.php` (the format), `ParameterBag/ParameterBag.php` (`resolveString()`'s pattern) | tests/equivalence.rs: 44 upstream YAML fixtures (`YamlFileLoader`) and 16 of the DI crate's rebuilt upstream test containers give equal graphs and the same emitted Rust both ways; 10 more are refused by both |
| A deprecated alias (public or not) is a method of the compiled container that triggers its deprecation and gets its target, as `PhpDumper::addDeprecatedAliases()` writes it; the XML reader reads its `<deprecated>` | `Dumper/PhpDumper.php` | php-dumper fixture: `testDirectlyAccessingDeprecatedPublicService` |
| A shared service whose properties, method calls or configurator fail is removed from the container again (it was shared before its setup, or after its last wither), so the next `get()` creates it again | `Dumper/PhpDumper.php` (`try { ... } catch (\Throwable $e) { unset(...); }`) | php-dumper fixture: `testDumpedContainerEvicts*` |
| A tagged iterator is read as the services it resolved to (the recorder's `untag()` for the XML input) | `oracle/recorders/di_container.php` | `tagged_iterators_are_read_as_their_services` |
| Scalars keep their PHP type where the XML text loses it (a float without a fractional part becomes an int, `"NULL"`/`"True"` become null/bool through `XmlUtils::phpize()`) | | `scalars_the_xml_text_loses` |
| Missing services (`on-invalid="exception"`) and constructor cycles are build errors with Symfony's messages; optional references to missing services resolve to null or are dropped; cycles through calls, properties and configurators are allowed | `CheckExceptionOnInvalidReferenceBehaviorPass.php`, `Exception/ServiceCircularReferenceException.php` (messages) | tests/refusals.rs (XML and builder cases) |
| Scopes: seeds by tag (`Config::request_scoped_tags`), id and `service_container`, propagated to every service that reaches one, eagerly or lazily | converter contract 0.2, section 4 | tests/refusals.rs; spikes/di-trial/demo tests |
| Emission: one accessor per service, shared services in cells, non-shared and inline ones built at each use, withers stored after their calls, lazy services and closures as closures, `get()` for public services and public aliases, `parameter()` for the compiled parameters (unescaped; `%env()%` unresolved) | `PhpDumper` (order of properties, calls, configurator) | spikes/di-trial/demo tests (symfony/demo's 548 services) |

### The compiled run-time container

`compile_container(&Graph, &RuntimeConfig)` writes the graph as a compiled
container of the DI port's run-time `Container`, the counterpart of
`PhpDumper`'s container class. The module has `container(registry)`,
`container_class(registry)` and `parameters()`. Each service is a factory
function that creates it as `ContainerBuilder::get()` does, through the
class registry's `ServiceCreator`. `build_support::watched_paths()` turns
the builder's tracked resources into `cargo::rerun-if-changed` paths.

| Contract | Source | Evidence |
|---|---|---|
| The same objects as `ContainerBuilder::get()`: constructors and factories through the class registry, the definition's and the class's deprecations, sharing before the method calls (or after the last wither), properties, method calls (skipped for a missing `ignore` reference or an uninitialized one), the configurator with upstream's message, public services in `$this->services`, private ones in `$this->privates`, public aliases, removed ids with upstream's error, the compiled parameters frozen | `ContainerBuilder.php` (`createService()`, `callMethod()`, `shareService()`), `PhpDumper.php` (method map, aliases, removed ids) | fixtures/compiled-container: tests/equivalence.rs gets every public service and alias twice, then the removed ids, from both and compares objects, shared instances, deprecations and errors |
| As `PhpDumper`'s container, where `ContainerBuilder::get()` creates nothing: a parameter holding `%env()%` is a dynamic parameter, read with `getEnv()` on first use and kept; a service closure is a `Closure` (the DI crate's, whose errors reach its caller) giving the service or `null`; an iterator is a `RewindableGenerator` that leaves out missing services and yields (and counts) an `ignore_uninitialized` one only once it exists; a `ServiceLocator` tagged `container.service_locator` (what `ServiceLocatorTagPass` makes of a `!service_locator`) is an `Argument\ServiceLocator` whose factory is `getService()`: a shared service from its registry or its function, a non-shared one created each time, an `ignore_uninitialized` one only from the registry, `service_container` the container. Its provided types are all `?`: the graph does not keep a `TypedReference`'s type. A lazy service is a lazy proxy (`ServiceCreator::lazy_proxy()`), shared at once; its real instance is created on first use, the deprecation triggered again then, as `PhpDumper`'s `$lazyLoad` call does. Closures, generators, locators and lazy proxies keep the container as PHP's do, and are freed with it (the DI crate's `container_link`) | `PhpDumper.php` (`getDynamicParameter()`, `ServiceClosureArgument`, `IteratorArgument`, `ServiceLocatorArgument`, `addNewInstance()`, lazy services), `Container.php` (`getService()`), `LazyServiceInstantiator.php` | fixtures/compiled-container tests/dumped_features.rs; `closures_iterators_locators_lazy_services_and_env_parameters_are_compiled` |
| As `PhpDumper`'s container: a `ServiceLocatorArgument` that no tag made a service is an `Argument\ServiceLocator` whose references are in its service map (created on first use, as the tagged one's) and whose other values are given as they are; a definition with errors throws a `RuntimeException` with its first error when it is created (`getErrors()`); a class made of env vars (`'%env(FOO)%'`) is read with `getEnv()` when the service is created; a shared service that its own creation got again (through a locator or a closure) is the one it shared then (`if (isset($container->services['id'])) return ...;`) | `PhpDumper.php` (`dumpValue()` of a `ServiceLocatorArgument`, `addService()` of an errored definition, `addServiceInstance()`) | fixtures/php-dumper: `testServiceLocatorArgument`, `testDecoratedFactoryServiceKeepsReentrantInstance`, `testEnvParameter` |
| Expressions as `PhpDumper` compiles them: an argument or property `new Expression(...)` is evaluated each time it is built (`Container::evaluate_expression()`, with the DI crate's `ExpressionLanguage`; `container` is the container, `service()`, `parameter()` and `env()` read it), and a `@=` factory gets `args`, a `ServiceLocator` of the definition's arguments by index. `service()` gets public services only (PHP's compiled code reads private ones too) | `PhpDumper.php` (`dumpValue()` of an `Expression`, `addNewInstance()` of an `@=` factory), `ExpressionLanguageProvider.php` | fixtures/php-dumper: `testEnvExpressionFunction`, `testExpressionInFactory`, `testDumpedContainerSharesBeforeSetupOnExpressionSelfReference` |
| An enum case, as an argument (`type="constant"`) or in a parameter, is taken from the class registry when it is used (`ServiceCreator::constant()`, `Error: Undefined constant` when the class does not declare it); a parameter that holds one is a dynamic parameter, as `PhpDumper` makes it | `PhpDumper.php` (`dumpValue()` of a `UnitEnum`, `exportParameters()`) | fixtures/php-dumper: `testDumpHandlesEnumeration`; tests/equivalence.rs `enumeration` |
| An inline constructor argument of `new Class(...)` (not of a factory) whose properties, calls or configurator can get the service again is created first and set up once the service is shared, as PhpDumper's dumps of `container_almost_circular.php` do | `PhpDumper.php` (`addInlineService()`), Fixtures/php/services_almost_circular_*.php | fixtures/php-dumper: `testAlmostCircular` (public and private) |
| `RuntimeConfig::lazy_proxies = false` is `PhpDumper` with `setProxyDumper(new NullDumper())`: lazy services are created as other services, so a constructor cycle through one is refused | `PhpDumper.php` (`isProxyCandidate()`), `NullDumper.php` | fixtures/php-dumper: `testCircularReferenceAllowanceForLazyServices` |
| Refused at build time, located by service or parameter: lazy services tagged `proxy` without an `interface`, services tagged `container.tracked_for_reset`, `%env()%` inside an array parameter; and, as `compile()`, missing services and constructor cycles | | tests/runtime_container.rs |
| A tracked file, directory, file existence or glob resource is a path for Cargo to watch, once each | `Config/Resource/*.php` (what each resource checks) | `the_watched_paths_are_the_resources_files_once`; the fixture's build script reruns when `config/` changes |

A refusal has a `Location`: the line of the XML file, or the service id
(for an inline definition, the named service that holds it) or parameter
name of a `ContainerBuilder`.

## Refusals

Anything outside the table is refused at build time, never approximated.
The messages name the construct as `XmlDumper` writes it, so both readers
refuse it with the same text:

| Input | Message |
|---|---|
| A reference to a missing service | `The service "a" has a dependency on a non-existent service "b".` |
| A constructor (or factory) cycle | `Circular reference detected for service "a", path: "a -> b -> a".` |
| A `%name%` of a parameter that does not exist | `You have requested a non-existent parameter "name".` |
| A decorated (unresolved) or abstract definition | `unsupported attribute decorates="b" on <service>`, `unsupported attribute abstract="true" on <service>` |
| A definition whose file is named by an env var (a file named plainly is left out: its classes are in the class registry) | `unsupported element <file> named by an env var in a service` |
| A definition without a class and without a factory | `service "a" has no class` |
| An abstract argument of a service | Symfony's `Argument "$baz" of service "foo" is abstract: should be defined by Pass.` |
| Expressions (only in `emit()`: the run-time container evaluates them), strings that are not UTF-8 (a `type="binary"` string of UTF-8 text, such as one with control characters, is read), service locators (tagged or not; only in `emit()` for the untagged ones) | `unsupported argument type="expression"` (`binary`, `service_locator`, `tagged_locator`) |
| A service closure of something other than a reference | `unsupported argument type="service_closure" of a value that is not a reference` |
| A parameter holding a reference, definition, argument object, expression or binary string (and an enum case, only in `emit()`) | `unsupported parameter type "service"` (`expression`, `binary`, ...) |
| Any other object | Symfony's `Unable to dump a service container if a parameter is an object or a resource, got "stdClass".` |
| An uncompiled `ContainerBuilder` | Symfony's `Cannot dump an uncompiled container.` |
| An env var with a placeholder that nothing uses | Symfony's `Environment variables "FOO" are never used. Please, check your container's configuration.` |
| A closure, inline service or iterator inside an iterator; a synthetic service that becomes request-scoped | as worded in `emit.rs` |

The XML reader also refuses every element and attribute it does not know,
with its line (`unsupported attribute tag="..." on <argument>` for a
tagged iterator, for example).

## Checks

```sh
cargo test -p symfony-di-emitter -p di-trial-demo -p compiled-container-fixture
```

Tests that read `upstream/` (the YAML fixtures) skip, with a note, when it
is not fetched.
