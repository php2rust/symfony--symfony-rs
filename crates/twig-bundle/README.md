<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony TwigBundle

Private workspace crate: a port of `symfony/twig-bundle` v8.2.3
(`2d802f17`), grown one part at a time: so far `TwigBundle`, the bundle's
service files, its `twig` configuration tree, `TwigExtension`, the
compiler passes, `TemplateController`, `TemplateRouteProcessor`,
`TemplateIterator` and `TemplateCacheWarmer`.
MIT; Symfony source and tests copyright Fabien Potencier. Unofficial, not
affiliated with or endorsed by Symfony.

The bundle wires Twig's classes into the container by name. It works on
symfony-dependency-injection's `ContainerBuilder`. `register_classes()`
declares the package's own classes to a container's class registry, as
PHP's autoloader finds them (the extension's `Configuration`, which
`Extension::getConfiguration()` reflects, the compiler passes,
`TemplateCacheWarmer`'s `getSubscribedServices()`, which the container's
service subscriber pass reads, and the constructors of
`TemplateCacheWarmer` and `TemplateIterator`, which a booted container
instantiates).

## The service files

Each `Resources/config/*.php` file is embedded under
`vendor://symfony/twig-bundle/Resources/config` with its Rust port, which
the `PhpFileLoader` that loads the file runs (`resources::config::
php_files()`). None of the six files asks PHP about the install.

| Contract | Source | Evidence |
|---|---|---|
| The six service files (`console.php`, `form.php`, `importmap.php`, `mailer.php`, `twig.php`, `validator.php`): each loaded into an empty container leaves upstream's definitions (class, flags, factory, configurator, arguments, method calls, tags, decoration), aliases and parameters, in upstream's order; `twig.php`'s `container.preload` classes | `Resources/config/*.php` | 6 recorded containers |
| `lint:twig` (`command::LintCommand`): the bridge's command with the bundle help, and a file name that starts with `@` located by `FrameworkBundle`'s console application's kernel (`getKernel()` through the console's `ApplicationSubclass::kernel()`); PHP's `\Error` without an application. | `Command/LintCommand.php` | lint_command_test (3; help, a bundle path and the error recorded from PHP 8.4: `scripts/record.sh twig-bundle-lint-command`) |

The recorded containers come from PHP (`scripts/record.sh
twig-bundle-services`, `tests/data/services.json`). The replay compares
only what PHP recorded, with framework-bundle's dump helpers.

## The configuration tree, the extension and the passes

`TwigExtension::load()` loads the service files through a
`PhpFileLoader` of the embedded `Resources/config` and processes the
configuration with `Configuration`. What it asks PHP about the install
(`ContainerBuilder::willBeAvailable()` for symfony/form, console,
translation, validator, mailer and asset-mapper) is asked of the
container's class registry; `file_exists()` of the default path and the
bundles' template directories reads the file system. PHP's warnings (an
undefined key in the `paths` normalization, a `foreach` over a `null`
`kernel.bundles_metadata`) are not reported; the code goes on as PHP does
after them.

| Contract | Source | Evidence |
|---|---|---|
| The `twig` tree: its defaults, the form themes (the default theme first), globals (`@service`, `@@` escaping, `id`/`type`, values), the `paths` normalization (XML elements, paths in the default namespace), validation and error messages; `YamlReferenceDumper`'s reference of it | `DependencyInjection/Configuration.php` | ConfigurationTest (4 of 4); 38 recorded cases and the reference dump |
| `load()`: the service files each installed component needs, the mailer's HTML-to-text converter and locale switcher, the form resources and default path parameters, the escaper's charset, the date and number formats, the loader paths (configured ones, bundle overrides, bundles' views or templates directories, the default path, escaped for the parameter bag), globals, the cache (a path, the template cache chain, or none, by `auto_reload`, `debug` and the build directory), autoescaping, the environment's options, the `twig.extension`, `twig.loader` and `twig.runtime` autoconfiguration, and the `#[AsTwigFilter]`, `#[AsTwigFunction]`, `#[AsTwigTest]` attribute configurators | `DependencyInjection/TwigExtension.php` | TwigExtensionTest (15 of 16: 1 `n/a`); 30 recorded loads |
| `AttributeExtensionPass`: `autoconfigureFromAttribute()` tags the service (and as a runtime for a non-static method), refusing a class that is already a Twig extension with upstream's messages; `process()` registers an `AttributeExtension` for each tagged service | `DependencyInjection/Compiler/AttributeExtensionPass.php` | AttributeExtensionTest (2 of 2); the extension's recorded attribute configurators |
| Run-time constructors (`services::register_classes`, called by `register_classes`) of `twig` (`Twig\Environment`), `twig.loader.native_filesystem`, `twig.runtime_loader`, `twig.runtime.escaper` and `twig.extension.debug`, and of `Twig\Extension\StringLoaderExtension` (a service of the application, for `template_from_string()`), as the bridge's thread-safe services; `EnvironmentConfigurator::configure()`: the date and interval formats, the timezone when one is set, the number format. Its undefined filter and function callbacks change only how templates compile, which the build does | `DependencyInjection/Configurator/EnvironmentConfigurator.php` | `services_test` (2) |
| Run-time constructors (`bridge_services::register_classes`, called by `register_classes`) of the bridge's services: `twig.app_variable` (`AppVariable`), `twig.profile` (each environment's `ProfilerExtension` profiles into its own Twig profile, as Twig's are bound to a thread: a profile service is an id, its profile kept per thread), `data_collector.twig` (`TwigDataCollector` over that profile), `twig.extension.assets` (`AssetExtension`), `twig.extension.expression` (`ExpressionExtension`), `twig.error_renderer.html` (`TwigErrorRenderer` with its static `isDebug()` factory), `twig.extension.profiler` (no stopwatch yet), `twig.extension.debug.stopwatch` (`StopwatchExtension` over the `debug.stopwatch` service), `twig.extension.weblink` (`WebLinkExtension` over the `request_stack` service), `twig.extension.trans` (no translator service yet), `twig.extension.routing` (over the `router` service: `ServiceUrlGenerator` calls its `generate()` and passes on its routing exceptions), `twig.extension.httpkernel`, `twig.extension.httpfoundation` (over the `url_helper` service), `twig.extension.serializer` and `twig.runtime.serialize` (`SerializerRuntime` over the `serializer` service), `workflow.twig_extension`, `twig.translation.extractor`, `twig.extension.emoji` (feature `emoji`; without it the container removes the service) and `twig.validator` (feature `validator`); upstream's `TypeError` for a wrong argument | `Resources/config/twig.php` | `bridge_services_test` (5) |
| Run-time constructor of `Twig\Extension\AttributeExtension` (`attribute_extension::register_classes`, called by `register_classes`): `new AttributeExtension($class)` reads the class's `getMethods()` (inherited ones too) and their `#[AsTwigFilter]`, `#[AsTwigFunction]` and `#[AsTwigTest]` arguments (by position or name) from the class registry of the container that creates it, for twig-rs's `AttributeExtension`; the environment registers it under that class (`getExtension($class)`), and a non-static method's runtime is the container's service (`getRuntime($class)`). An `isSafeCallback`, a `deprecationInfo` or a parameter default that is not a scalar or `[]` is refused with a `LogicException` | `twig/twig` `src/Extension/AttributeExtension.php` | AttributeExtensionTest::testExtensionWithAttributes (functional) |
| `LazyExtensionPass`: an extension with dependencies is a lazy service, one whose callables are only declared with attributes is a runtime behind an `AttributeExtension`; a thread's environment creates its lazy extensions when it is built (PHP: at the first use) | `DependencyInjection/Compiler/LazyExtensionPass.php` | LazyExtensionPassTest (one case `n/a`: an older Twig) |
| `TemplateController`: `templateAction()` and `__invoke()` as one method, with the cache options, status code and headers; Twig is called by method name; the LogicException message without Twig | `Controller/TemplateController.php` | TemplateControllerTest (6 of 7; testMethodSignaturesMatch n/a: one Rust method) |
| `TemplateRouteProcessor`: a route's `template` is rendered by `TemplateController` | `Routing/TemplateRouteProcessor.php` | TemplateRouteProcessorTest (4 of 4), TemplateRouteTest (3 of 3) |
| The functional kernels: a kernel with only `TwigBundle`, kernels with `FrameworkBundle` that render templates, attribute and lazy extensions, a form with a theme picked at run time, the moved classes. The recorded classes and results come from PHP (`scripts/record.sh twig-bundle-functional-kernel`) | `Tests/Functional/*.php`, `Tests/MovedClassesTest.php` | EmptyAppTest, NoTemplatingEntryTest, AttributeExtensionTest, LazyExtensionTest, FormThemesWarmupTest, TemplateRouteTest, MovedClassesTest: all cases that this Twig has |
| `ExtensionPass`: removes the extensions whose components are missing (asked of the class registry) and tags those whose services exist, adds the Twig bridge's `Email` and `Form` template paths (from `FormExtension`'s file in the registry) to the loader and the template iterator (the feature `email-templates` has the compiled templates of `NotificationEmail`), aliases `twig.loader.filesystem` | `DependencyInjection/Compiler/ExtensionPass.php` | ExtensionPassTest (2 of 2) |
| `SafeClassPass`: an `addSafeClass` call per `twig.safe_class` resource tag, with upstream's strategy validation and messages | `DependencyInjection/Compiler/SafeClassPass.php` | SafeClassPassTest (11 of 11); TwigExtensionTest::testRuntimeLoader |
| `RuntimeLoaderPass`: the runtime loader's service locator, by class (a `null` class is the key `""`) | `DependencyInjection/Compiler/RuntimeLoaderPass.php` | TwigExtensionTest::testRuntimeLoader |
| `TwigEnvironmentPass`: `addExtension` calls by priority, the Twig bridge's extensions first, before the existing calls | `DependencyInjection/Compiler/TwigEnvironmentPass.php` | TwigEnvironmentPassTest (2 of 2) |
| `TwigLoaderPass`: one tagged loader is aliased, more are added to the chain loader by priority (`krsort`); none is upstream's `LogicException`, a non-scalar priority PHP's `TypeError` | `DependencyInjection/Compiler/TwigLoaderPass.php` | TwigLoaderPassTest (5 of 5) |
| `TwigBundle`: `build()` adds the six passes with upstream's types and priorities; its container extension is `TwigExtension` | `TwigBundle.php` | Rust tests (no upstream test) |

## The template iterator and the cache warmer

Both are run-time services. `TemplateIterator` calls the `kernel`
service's `getBundles()` and each bundle's `getName()` and `getPath()`
as PHP methods; `TemplateCacheWarmer` calls the `twig` service's
`getCache()`, `setCache()` and `load()`, so any object the container
gives for `twig` (a Twig port's `Environment`) is warmed. `catch (Error)`
catches `Twig\Error\Error` and the three error classes Twig throws
(`LoaderError`, `RuntimeError`, `SyntaxError`).

| Contract | Source | Evidence |
|---|---|---|
| `TemplateIterator`: the default path's templates (without `bundles/`), each bundle's `Resources/views` or `templates` directory under `@Name` (the name without `Bundle`) and `@!Name`, the default path's `bundles/<BundleName>` overrides, the configured paths by namespace; Finder's files, links followed, by name pattern, sorted by name; `array_unique`, computed once | `TemplateIterator.php` | TemplateIteratorTest (5 of 5); a Rust test through the class registry |
| `TemplateCacheWarmer`: optional; the `twig` service from its locator; nothing for a `NullCache`, nor for a warm-up cache without a build directory; the warm-up cache swapped in and the original restored afterwards (also when an error propagates); Twig's errors on `load()` swallowed, others thrown | `CacheWarmer/TemplateCacheWarmer.php` | Rust tests (no upstream test) |
| The form services of `form.php` (`form_services`, also from `bridge_services::register_classes()`): `twig.extension.form` (`FormExtension`, without a translator), `twig.form.engine` (the default themes and the `twig` service; each thread's environment gets an engine of its own, which `reset()` resets) and `twig.form.renderer` (a `twig.runtime`: `FormRenderer` over that engine, without a CSRF token manager); `FormExtension`'s file is the bridge's under `vendor://` when the registry does not know it, so the extension pass adds the embedded form themes | `Resources/config/form.php` | `form_services_test` (1: a container from FrameworkBundle's and TwigBundle's `form.php` with `FormPass` renders `{{ form(form) }}` as PHP, `scripts/record.sh twig-bundle-form-services`) |
| `constant()` and `enum()` in templates know the constants of `symfony_expression_language::application_constants` | `EnvironmentConfigurator` | `tests/services_test.rs` |

The recorded cases come from PHP (`scripts/record.sh
twig-bundle-extension`, `tests/data/extension.json`) and are compared
identically: processed configurations with keys in order, and containers
definition by definition, with the exceptions and deprecations.
