# Symfony FrameworkBundle

Private workspace crate: a port of `symfony/framework-bundle` v8.1.10
(`2332352f`), grown one part at a time: so far the bundle class, its own compiler
passes, its `framework` configuration tree and its service files. MIT; Symfony source and tests copyright Fabien
Potencier. Unofficial, not affiliated with or endorsed by Symfony.

The passes work on symfony-dependency-injection's `ContainerBuilder`,
which runs no PHP. A class is its class metadata in the container's class
registry, which answers `is_subclass_of()` and `method_exists()`. A static
method a pass calls (`$collectorClass::getTemplate()`) gives the value its
metadata declares, and a missing one is refused with a `LogicException`.

| Contract | Source | Evidence |
|---|---|---|
| `AddDebugLogProcessorPass`: with the profiler, Monolog's logger prototype and the debug log processor, the prototype's configurator pushes the debug logger | `DependencyInjection/Compiler/AddDebugLogProcessorPass.php` | 4 recorded cases |
| `AssetsContextPass`: without a router request context, the base path and secure parameters default to `""` and `false`; with one, null parameters become inline definitions calling `getBaseUrl()` / `isSecure()` on it; a missing parameter is upstream's `ParameterNotFoundException` | `DependencyInjection/Compiler/AssetsContextPass.php` | 6 recorded cases |
| `DeprecateJsonStreamerValueTransformerTagPass`: services tagged only `json_streamer.value_transformer` also get `json_streamer.property_value_transformer`, with upstream's deprecation; abstract services refused | `DependencyInjection/Compiler/DeprecateJsonStreamerValueTransformerTagPass.php` | DeprecateJsonStreamerValueTransformerTagPassTest (1 of 1); 3 recorded cases |
| `ErrorLoggerCompilerPass`: the error handler configurator logs to `monolog.logger.php` (unless logging is off) and `monolog.logger.deprecation` | `DependencyInjection/Compiler/ErrorLoggerCompilerPass.php` | ErrorLoggerCompilerPassTest (2 of 2); 5 recorded cases |
| `JsonPathPass`: each `json_path.function` tag's arity and return type (`FunctionReturnType::from()` of a string, read from the enum's cases in the class registry; upstream's `ValueError` for a value no case has) as `json_path.crawler`'s second argument | `DependencyInjection/Compiler/JsonPathPass.php` | JsonPathPassTest (3 of 3), 1 unit test |
| `ProfilerPass`: data collectors added to the profiler by priority then discovery order (`SplPriorityQueue`); templates from the tag, or from `getTemplate()` for `TemplateAwareDataCollectorInterface` subclasses; the `data_collector.templates` parameter; upstream's message for a template without an id | `DependencyInjection/Compiler/ProfilerPass.php` | ProfilerPassTest (3 of 3); 4 recorded cases |
| `RemoveUnusedSessionMarshallingHandlerPass`: the marshalling handler removed unless a service decorates `session.marshaller` | `DependencyInjection/Compiler/RemoveUnusedSessionMarshallingHandlerPass.php` | 2 recorded cases |
| `TestServiceContainerWeakRefPass` and `TestServiceContainerRealRefPass`: the private services locator (private and `container.private` services, decorators' inner services, private aliases followed to their target), then pointed at the services left after optimization; the test container's renamed ids, non-shared services and private shared services | `DependencyInjection/Compiler/TestServiceContainerWeakRefPass.php`, `DependencyInjection/Compiler/TestServiceContainerRealRefPass.php` | TestServiceContainerRefPassesTest (1 of 1); 4 recorded cases (two through `compile()`) |
| `TranslationLintCommandPass` and `TranslationUpdateCommandPass`: the `lint:translations` and `translation:extract` commands removed when the translator or the writer (classes resolved from parameters) lacks what they need | `DependencyInjection/Compiler/TranslationLintCommandPass.php`, `DependencyInjection/Compiler/TranslationUpdateCommandPass.php` | 9 recorded cases |
| `UnusedTagsPass`: unused tags logged with the known and defined tags that contain them or are within a third of their length in Levenshtein distance | `DependencyInjection/Compiler/UnusedTagsPass.php` | UnusedTagsPassTest (1 of 2, 1 `n/a`); 2 recorded cases |
| `ContainerBuilderDebugDumpPass`: in debug, the container dumped as XML into the `debug.container.dump` file through a `ConfigCache` with the container's resources; a fresh cache is kept; the `.ser` serialization is refused with upstream's log message (PHP cannot serialize a ContainerBuilder either) | `DependencyInjection/Compiler/ContainerBuilderDebugDumpPass.php` | 2 unit tests |
| `PhpConfigReferenceDumpPass`: `config/reference.php` written with the `AppReference` and `RoutesReference` doc comments, the array shapes of each bundle's configuration (the extensions of the bundles in `.kernel.bundles_definition` and their known environments), the bundle and `when@env` shapes, a resource on each bundle class and the file; a write error ignored | `DependencyInjection/Compiler/PhpConfigReferenceDumpPass.php` | PhpConfigReferenceDumpPassTest (3 of 4); the generated file compared with `Tests/Fixtures/reference.php` |
| `VirtualRequestStackPass`: without `.virtual_request_stack`, the debug event dispatcher and log processor get `request_stack` | `DependencyInjection/VirtualRequestStackPass.php` | 4 recorded cases |
| `AbstractController` and `ControllerHelper` (which derefs to it): the subscribed services, `getParameter()` (a `ServiceNotFoundException` without a parameter bag), `generateUrl()`, `forward()` (a sub request with `_controller` in its attributes), `redirect()`, `redirectToRoute()`, `json()` (through the serializer when there is one), `file()`, `addFlash()`, `isGranted()`, `getAccessDecision()`, `denyAccessUnlessGranted()` (the access decision's message and the attributes as a list), the `render*()` methods (forms made views, 422 for a submitted invalid form), `stream()`, `createNotFoundException()`, `createAccessDeniedException()`, the form shortcuts, `getUser()`, `isCsrfTokenValid()`, `addLink()`, `sendEarlyHints()`. Services with a Rust interface (HTTP kernel, request stack, token storage, authorization checker, CSRF token manager, parameter bag, link serializer) are read through it; the router, the serializer, Twig and the form factory are called by method name. The message of `addFlash()` for a session without a flash bag names `SessionInterface`, not the session's own class | `Controller/AbstractController.php`, `Controller/ControllerHelper.php` | AbstractControllerTest (39 of 39) and ControllerHelperTest (39 of 40; testSync n/a) |
| `RedirectController`: `redirectAction()` (the current route's parameters, the query with `keepQueryParams`, 301/302/307/308, 410 or 404 for an empty route), `urlRedirectAction()` (full and protocol-relative URLs, the request's query string, the port of the scheme), `__invoke()` (`invoke()`: the `path` or `route` route parameter, the "Ambiguous" and "required" messages); the URL generator is called by method name | `Controller/RedirectController.php` | RedirectControllerTest (13 of 13) |
| `TemplateController`: `templateAction()` and `__invoke()` as one method (`template_action()`), with the cache options, status code and headers; Twig (the `twig` service) is called by method name; the LogicException message without Twig | `Controller/TemplateController.php` | TemplateControllerTest (6 of 7; testMethodSignaturesMatch n/a: one Rust method) |

The recorded cases come from PHP (`scripts/record.sh
framework-bundle-passes`, `tests/data/passes.json`). The Rust replay
compares definitions, aliases, parameters, the compiler log,
deprecations and exceptions.

## The configuration tree

`Configuration` builds the `framework` tree on symfony-config. What
upstream asks PHP about the install (`class_exists()`,
`interface_exists()`, `ContainerBuilder::willBeAvailable()`, a class
constant) is asked of the class registry given to
`Configuration::new()`; what it asks of the PHP build (sysvsem for
`SemaphoreStore::isSupported()`, the `OPENSSL_CIPHER_*` constants, the
pcntl `SIG*` constants) is the `Platform`. PHP warnings the tree's
closures would raise (a `foreach` over a non-array) are not reported;
the closures go on as PHP does after the warning.

| Contract | Source | Evidence |
|---|---|---|
| The `framework` tree: every section, its defaults (some depending on debug and on what is installed), normalization, validation, deprecations and error messages; `YamlReferenceDumper`'s reference of it | `DependencyInjection/Configuration.php` | ConfigurationTest (35 of 35); 140 recorded cases and 2 reference dumps |

The recorded cases come from PHP (`scripts/record.sh
framework-bundle-configuration`, `tests/data/configuration.json`) and
are compared identically, keys in order, with their deprecations.

## The service files

Each `Resources/config/*.php` file is embedded under
`vendor://symfony/framework-bundle/Resources/config` with its Rust port,
which the `PhpFileLoader` that loads the file runs (`resources::config::
php_files()`). What a file asks PHP (`class_exists(LazyString::class)` in
`messenger.php`, `EmailValidator`'s file in `validator.php`) is asked of
the container's class registry; `validator.php`'s `load()` globs the
constraint validators' files on disk.

| Contract | Source | Evidence |
|---|---|---|
| The 63 service files other than `validator.php`: each loaded into an empty container leaves upstream's definitions (class, parent, flags, deprecation, factory, configurator, arguments, method calls, properties, tags, decoration, changes), aliases and parameters, in upstream's order | `Resources/config/*.php` | 63 recorded containers |
| `validator.php`, with the constraint validators its `load()` registers (abstract, excluded, tagged; `.abstract.` ids for abstract classes) | `Resources/config/validator.php` | the extension's recorded containers with validation enabled (below) |

The recorded containers come from PHP (`scripts/record.sh
framework-bundle-services`, `tests/data/services.json`).

## The extension

`FrameworkExtension::load()` processes the configuration with
`Configuration` and loads the service files through a `PhpFileLoader` of
the embedded `Resources/config`. What it asks PHP about the install
(`class_exists()`, `interface_exists()`,
`ContainerBuilder::willBeAvailable()`, a class's file for the
translator's directories) is asked of the container's class registry;
`extension_loaded()` (`session`, `intl`) reads the `Platform`.
`CachePoolPass::getServiceProvider()` is ported with it, as symfony/cache's
`DependencyInjection` namespace is not.

| Contract | Source | Evidence |
|---|---|---|
| `load()`: the core services and parameters (secret, locales, trusted proxies and hosts, error controller, test client), the request, assets, HTTP cache, ESI, SSI, fragments, translator (directory discovery, resource files, globals, pseudo-localization, providers), debug and error handler, router, property access, secrets, exception listener, type info, property info, cache pools, session, CSRF and profiler sections, the disabled paths of every other section, and the interfaces and attributes the container autoconfigures; upstream's errors | `DependencyInjection/FrameworkExtension.php` | 53 recorded containers |
| `load()`'s form section (CSRF field, token id, the violation mapper when `ValidatorExtension::$violationMapper` exists) and validation section (mapping files from the bundles, `config/validator` and `mapping.paths`, attribute and static method mapping, the mapping cache, the not-compromised-password and email validators, property info auto-mapping); upstream's errors | `DependencyInjection/FrameworkExtension.php` | 16 recorded containers |
| `load()`'s HTTP client section (transport options, PSR-18 and HTTPlug adapters, URI templates, mock response factories, scoped clients with their scoping, caching, throttling and retry decorators), mailer section (transports, message bus, transport factories of the installed bridges, envelope, headers, DKIM and S/MIME, webhook request parsers), HTML sanitizer section (every sanitizer's config calls) and asset mapper section (paths with the bundles' public directories, excluded patterns as `Glob::toRegex()` gives them, the public directory from `composer.json`, dev server, precompression); upstream's errors | `DependencyInjection/FrameworkExtension.php` | 16 recorded containers; `composer.json`'s `extra.public-dir` is not recorded |
| `load()`'s serializer section (mapping files from the bundles, `config/serializer` and `mapping.paths` as loader definitions, the attribute loader and its autoconfiguration, the metadata cache in debug, name converter, default context binding, handlers, named serializers), JSON streamer section, lock section (flock and semaphore stores, DSN and service stores, combined stores, factories and their aliases), semaphore section (DSN, service, env and `lock://` stores) and rate limiter section (lock factory, storage, compound limiters); upstream's errors | `DependencyInjection/FrameworkExtension.php` | 18 recorded containers |
| `load()`'s workflow section (metadata stores, transitions per workflow type with weighted arcs, guards and their listener, marking stores, validators, registry strategies, audit trail), scheduler section, messenger section (transport bridges, buses with the default middleware and their order, transports with retry strategies, rate limiters, serializers and failure transports, routing checks, the senders and serializers locators), notifier section (chatter and texter transports, channels and the message bus, transport factories of the installed bridges, admin recipients, webhook request parsers), webhook section (routing, signer, request parser, the transport's error without the HTTP client) and remote event section; upstream's errors | `DependencyInjection/FrameworkExtension.php` | 19 recorded containers |

The recorded containers come from PHP (`scripts/record.sh
framework-bundle-extension`, `tests/data/extension.json`): the first is
compared in full and in order, the others by what they change. The
Symfony components symfony/demo does not install (serializer, messenger,
lock and the others `upstream.tsv` pins for this recorder) are autoloaded
from their checkouts in `upstream/`.

Every section is ported. Upstream's
refusal of the `symfony/symfony` package (`InstalledVersions`) is not
ported: the port has no Composer install to ask.

The test case of the extension (`FrameworkExtensionTestCase` with
`PhpFrameworkExtensionTest` and `YamlFrameworkExtensionTest`) runs in
`tests/framework_extension/` on upstream's fixture files: the YAML files
through `YamlFileLoader`, the PHP files through a port that replays what
each one did to the container in PHP (`scripts/record.sh
framework-bundle-extension-test-case`, `tests/data/extension_test_case.json`,
which also records PHPUnit's results, the classes and the platform).
Pending: the workflow validation tests (no `WorkflowValidatorPass`) and the
two tests that create the validator service at run time.

## The bundle

`FrameworkBundle` is `FrameworkBundle.php`. `addCompilerPassIfExists()`
asks the container's class registry: the passes of the components this
port links (routing, http-kernel, framework-bundle) are added directly,
and the passes of components it does not link come from the registry,
whose class must give the pass through its constructor. No
`ClassExistenceResource` is tracked, as symfony-config does not have one.

| Contract | Source | Evidence |
|---|---|---|
| `build()`: every pass with upstream's type and priority, in upstream's order; the debug passes (and `PhpConfigReferenceDumpPass` with `.kernel.config_dir` and `.kernel.bundles_definition`) when `kernel.debug` is set; `KernelEvents::ALIASES` and the hot path events for `AddEventAliasesPass` | `FrameworkBundle.php` | 5 unit tests |
| `boot()`: `Request::enableHttpMethodParameterOverride()`, `setAllowedHttpMethodOverride()` (upstream's error for GET, HEAD, CONNECT and TRACE), `BinaryFileResponse::trustXSendfileTypeHeader()` and the `mime_types` service, from the container's parameters | `FrameworkBundle.php` | 2 unit tests |
| `#[RequiredBundle]` (ServicesBundle, then ConsoleBundle with `ignoreOnInvalid`) and the `framework` extension | `FrameworkBundle.php` | 2 unit tests |

## The micro kernel

`kernel::MicroKernel<K>` is `use MicroKernelTrait;` for a kernel `K`
(a `MicroKernelSubclass`), under http-kernel's `Kernel`. Its hooks
default to the trait's, `KernelTrait`'s methods included.

| Contract | Source | Evidence |
|---|---|---|
| `getCacheDir()`, `getBuildDir()`, `getShareDir()` from `APP_CACHE_DIR`, `APP_BUILD_DIR`, `APP_SHARE_DIR` (relative to the project directory, `false` turning the share directory off); `getLogDir()` from `APP_LOG_DIR` as it is; `getConfigDir()` overridable | `Kernel/MicroKernelTrait.php` | MicroKernelTraitTest (3), 1 unit test |
| `registerBundles()` (`FrameworkBundle` without `config/bundles.php`), `getBundlesDefinition()` (`FrameworkBundle` in all environments by default, with the bundles it requires), `getKernelParameters()` (the charset, each bundle's namespace, the known and allowed environments) | `Kernel/MicroKernelTrait.php` | MicroKernelTraitTest (6), 1 unit test |
| `boot()` of a micro kernel on its compiled `ContainerBuilder`: the `cache_warmer` warm-up, the bundles' `boot()`, the container's parameters (`configureContainer()` given a `ContainerBuilder`, or the default `packages/*.yaml` imports from an overridden config directory) | `Kernel/MicroKernelTrait.php`, http-kernel `Kernel.php` | MicroKernelTraitTest (2) |
| A booted micro kernel handles requests: the routes of `configureRoutes()` or of the trait's imports, controllers that are the kernel's methods, `#[Route]` attribute routes of the kernel's file, the controllers that point to the kernel object (`[$this, 'method']`, `$this->method(...)`, an invokable kernel's class) given to the `kernel` service, the kernel's own methods as service factories (`MicroKernelSubclass::call_method`), anonymous kernel classes, the kernel as its own `kernel.exception` subscriber (`MicroKernelSubclass::call_listener`), an invokable `#[AsCommand]` kernel as a console command (`MicroKernelSubclass::execute`), a debug kernel rebooted in a warm-up directory (the debug container dumped there) | `Kernel/MicroKernelTrait.php`, http-kernel `Kernel.php` | MicroKernelTraitTest (8: test, testAsEventSubscriber, testDefaultKernel, testSimpleKernel, testAnonymousMicroKernel, testFlexStyle, testKernelCommand, testRebootDumpsDebugContainerInWarmupDir) |
| `RouterCacheWarmer`: warms a `WarmableInterface` router (in the build directory or, without one, the cache directory), with upstream's `LogicException` for a router that is not one; optional; its subscribed `router` | `CacheWarmer/RouterCacheWarmer.php` | RouterCacheWarmerTest (4) |
| `routing::Router`: routes from the container's `routing.loader` for the resource and `resource_type`, the `%parameter%` placeholders of defaults, requirements, path, host, schemes, methods and condition resolved from `$parameters->get()` or the Symfony container's `getParameter()` (`%%` kept as `%`; upstream's `RuntimeException`s for `%env()%`, env-placeholder values and non-scalar parameters), the `ContainerParametersResource` and the container file resource added, `warmUp()` (builds the matcher and generator; returns their classes), the `LogicException` without parameters. `routing::DelegatingLoader` (default options and requirements, the re-entry `LoaderLoadException`), `routing::RedirectableCompiledUrlMatcher` (redirects to `RedirectController::urlRedirectAction` with the context's ports). The compiled routes are built in memory, as the routing crate's router does | `Routing/Router.php`, `Routing/DelegatingLoader.php`, `Routing/RedirectableCompiledUrlMatcher.php` | RouterTest 26 of 27 (`testCacheValidityWithContainerParameters` n/a: it reads the cache files), DelegatingLoaderTest 2 of 2, RedirectableCompiledUrlMatcherTest 2 of 2 |
| The routing services of a booted kernel: `routing::register_classes()` gives the constructors of `RequestContext` (with `fromUri()`; a shared `RequestContextObject`), `RequestContextResetter` (`__invoke()` as the configurator, `reset()`), `LoaderResolver`, the YAML, PHP, glob, directory and container route loaders, the attribute loaders (`AttributeRouteControllerLoader`, `AttributeFileLoader`, `AttributeDirectoryLoader`, `Psr4DirectoryLoader`, `AttributeServicesLoader`; their classes are read from the class registry of the container that creates them), `DelegatingLoader` and `Router` (a `RouterObject`: `warmUp()`, `getRouteCollection()`, `match()`, `generate()`, the context, options and `setConfigCacheFactory()`). `MicroKernelTrait::loadRoutes()` is the `kernel` service's method the container loader calls: `configureRoutes()` (`MicroKernelSubclass::configure_routes`) gets a `RoutingConfigurator` over the resolver's PHP-file loader; the trait's imports (`config/{routes}/<env>/*`, `config/{routes}/*`, `config/routes.yaml` or `config/{routes}.php`); the kernel file's `attribute` import is skipped for a kernel without a file, which stands for `<project dir>/<class>.php`; the controllers that point to the kernel object (`[$this, 'method']`, a closure bound to it that is not anonymous, the kernel's class for a kernel with `__invoke()`) get the `kernel` service | `Kernel/MicroKernelTrait.php`, `Routing/RequestContextResetter.php`, `Resources/config/routing.php` | tests/micro_kernel_trait.rs: `cache:warmup` with the router warmer gives PHP's recorded output; a booted kernel's `router` matches and generates the routes of `config/routes.yaml` |
| `routing::AttributeRouteControllerLoader`: the `AttributeClassLoader` whose routes' `_controller` is the class for `__invoke()`, `Class::method` otherwise, and whose default route names drop the `bundle_` and `controller_` keywords and an action method's `action` suffix | `Routing/AttributeRouteControllerLoader.php` | AttributeRouteControllerLoaderTest 2 of 2 |
| `CachePoolClearerCacheWarmer`: clears the named pools its `Psr6CacheClearer` has (upstream's `TypeError` for another clearer); not optional | `CacheWarmer/CachePoolClearerCacheWarmer.php` | tests/cache_pool_clearer_cache_warmer.rs (2; upstream tests it only in functional kernels) |
| `SodiumVault` as the `secrets.vault` service reads it at boot: the constructor (the path prefix from the secrets directory), `getLastMessage()`, `list()` of a vault without `list.php`, `loadEnvVars()` with the derived secret env var (`base64_encode(hash('sha256', $key, true))` of the decryption key, a string or `\Stringable`, as a `LazyString`); `secrets::register_classes()` gives its constructor and `LazyString::fromCallable()` of a closure (`secrets.decryption_key`) | `Secrets/AbstractVault.php`, `Secrets/SodiumVault.php` | SodiumVaultTest (1 of 13: testEmptySecretEnvVar), tests/sodium_vault_test.rs (2 more) |
| `test::web_test_assertions`: the assertions of `BrowserKitAssertionsTrait` and `DomCrawlerAssertionsTrait` (response status, redirects, headers, cookies, format; browser cookies and history; request attributes, route, flash messages; selectors, texts, titles, inputs, checkboxes, form values) on a thread-local client (`getClient()`), a failed response assertion carrying the server's `X-Debug-Exception` as its previous exception; `test::phpunit`: what they use of PHPUnit (`fail()`, `assertThat()`, `LogicalNot` with its `negate()` wording, `LogicalAnd`, `assertSame()`, `assertArrayHasKey()`, `assertNotEmpty()`) | `Test/BrowserKitAssertionsTrait.php`, `Test/DomCrawlerAssertionsTrait.php` | tests/web_test_case_test.rs: WebTestCaseTest 43 of 43. Limits: PHPUnit's exporter is not ported, so where PHPUnit prints the whole value (a failing `LogicalAnd`, `assertNotEmpty()`) the value reads `Class Object (...)`; a missing client's failure names `WebTestCase`, not the test class; `HttpClientAssertionsTrait` (profiles) is not ported |
| `WebTestCase`: `createClient()` boots the kernel, checks for `test.client` (`framework.test`) and returns a `KernelBrowser` over the kernel with the given server parameters, shared with the assertions; `$_SERVER['APP_RUNTIME_MODE']` set to `web=1` unless set, and removed by `tearDown()` with the client | `Test/WebTestCase.php` | tests/web_test_case_create_client.rs (not upstream's: FrameworkBundle tests it through its functional applications). The browser is made from `test.client`'s parts, not by the container. A booted kernel does not handle requests yet (the `http_kernel` services have no constructors) |
| `KernelBrowser`: http-kernel's `HttpKernelBrowser` over an application kernel; the kernel shut down between requests (not before the first) unless `disableReboot()`, `enableReboot()`, `getContainer()` (`test.service_container` when the container has it), `getKernel()`, `enableProfiler()` (only with a `profiler` service, enabled before the next request), `getProfile()` (`false` before a request or without a profiler) | `KernelBrowser.php` | tests/kernel_browser_test.rs: KernelBrowserTest 4 of 6 (1 `n/a`: `gc_collect_cycles()`; 1 pending: a booted kernel handling a request). Not ported: `getProfile()` with a profiler; `getSession()` and `loginUser()`: see the session row |
| `run_time_classes()`: the Rust constructors of the run-time classes FrameworkBundle's services use (cache warmers and clearers, the system cache pools of `AbstractAdapter::createSystemCache()`, the vault, `LazyString`, the test container, and the routing services of `routing::register_classes()`); `FrameworkBundle::build()` gives them to the classes its container's registry declares (Rust only: PHP's autoloader finds them) | `FrameworkBundle.php` | tests/micro_kernel_trait.rs (the booted kernels read `%env()%` parameters through the secrets loader) |
| `registerContainerConfiguration()`: `KernelTrait`'s, then the `framework.router` resource `kernel::loadRoutes` and the `kernel` service's `controller.service_arguments` and `routing.route_loader` tags, autoconfigured | `Kernel/MicroKernelTrait.php` | MicroKernelTraitTest (1), 1 unit test |
| The container a FrameworkBundle micro kernel builds and compiles (`initializeBundles()`, `buildContainer()`, `compile()`): every service, alias, parameter, tag and argument as `XmlDumper` writes them, with a `configureContainer(ContainerBuilder $c, LoaderInterface $loader)` | `Kernel/MicroKernelTrait.php`, `FrameworkBundle.php`, `DependencyInjection/FrameworkExtension.php` | 1 recorded kernel (166 services) |
| The same for a `Kernel` subclass with `registerContainerConfiguration()`: symfony/asset-mapper's test kernel (`http_client`, `assets`, `asset_mapper`, `test`, a `NullLogger` from `build()`), on that package's own install (its require-dev included, so `HttpClientPass` runs); booted, it holds the services PHP's booted container holds (`cache.system` a `PhpFilesAdapter`) | `Kernel.php`, `FrameworkBundle.php`, `DependencyInjection/FrameworkExtension.php` | 1 recorded kernel (`tests/test_kernel_recorded.rs`: the compiled container's XML, and the booted services) |
| A booted micro kernel with forms and validation: its form factory (`form.factory`) creates and submits forms with `constraints`, and their errors are PHP's. `run_time_classes()` gives the constructors of the validator services (`Validation::createValidatorBuilder()` with the builder's method calls, `getValidator()`, `ContainerConstraintValidatorFactory` over a service locator, `EmailValidator`, `PropertyInfoLoader`), the property-info and property-access services, and the form validator extension services; `ValidatorCacheWarmer` and `SerializerCacheWarmer` (optional; writing their metadata cache files with a build directory throws a `LogicException`); a mapping cache (`setMappingCache()`, non-debug kernels) and a translator are not ported. Not compared: PHP's boot gets `debug.error_handler_configurator` (no `ErrorHandler` here) and creates `property_info.constructor_extractor` (the `Form` class here has no members to reflect) | `FrameworkBundle.php`, `CacheWarmer/ValidatorCacheWarmer.php`, `Resources/config/{validator,form,property_info}.php` | 1 recorded kernel (`tests/form_validation_recorded.rs`: 4 submitted forms, and the booted services) |

The recorded kernel (`scripts/record.sh framework-bundle-kernel`,
`tests/data/kernel.json`) installs only symfony/framework-bundle and
symfony/console. The recorder gives the metadata of every class PHP
loaded, with the return values of the static hooks the compiler passes
call (`getProvidedTypes()`, `getSubscribedServices()`, ...), and the
compiled container. Both sides set `cache.prefix_seed`, whose default
holds the project directory; the port's `vendor://` paths are compared
as `vendor/`.

The recorded test kernel (`scripts/record.sh framework-bundle-test-kernel`,
`tests/data/test_kernel.json`) loads symfony/asset-mapper and its
require-dev closure from `upstream/` (`oracle/recorders/lib/upstream_install.php`).
It keeps the default `cache.prefix_seed`, so the port's kernel gives PHP's
project directory path; it reads no file there. The recording also lists
the services the booted container holds, for the run-time port to come.

## The test case

`test::KernelTestCase` is `Test/KernelTestCase.php`: a test class's
static state is a `KernelTestCase` value, and its overrides
(`getKernelClass()`, `createKernel()`, and `new $class($env, $debug)`,
which Rust cannot do from a class name) a `KernelTestCaseHooks`.
`test::TestContainer` is `Test/TestContainer.php`, the
`test.service_container` service: it reaches the kernel's container
through the kernel's `getContainer()` and its `$privates` and
`$factories` through the DI crate's `ContainerProtected`, on the compiled
`ContainerBuilder` a kernel boots (no container is dumped).

| Contract | Source | Evidence |
|---|---|---|
| `bootKernel()` (rebooting once when the boot ran `cache_warmer`), `getContainer()` (with upstream's `LogicException` without `test.service_container`), `createKernel()` (`environment` and `debug` options, then `APP_ENV`/`APP_DEBUG` from `$_ENV` or `$_SERVER`, then `test` and `true`), `getKernelClass()` (`KERNEL_CLASS`, with upstream's message), `ensureKernelShutdown()` (the `services_resetter` instantiated, the kernel shut down, the container reset, the HTTP cache directory removed), `tearDown()`. Rust has no cycle collector: a service is destroyed when the reset container forgets it. `Kernel::$freshCache` and `SelfCheckingResourceChecker::$cache` do not exist here; the assertion traits are not ported | `Test/KernelTestCase.php` | KernelTestCaseTest (1 of 1) |
| `TestContainer`: `has()`/`get()` through the private services locator, then the kernel's container; `set()` of a private service into `$privates` (upstream's error once it is initialized), of a non-shared one as a closure into `$factories` (upstream's error for anything else), of a public one into the container; renamed ids (aliases, decorated services); `initialized()` of a private shared service in `$privates`; `reset()` ignored; parameters, `compile()`, `isCompiled()`, service and removed ids from the kernel's container | `Test/TestContainer.php` | TestServiceContainerTest's assertions on a kernel that loads its `services.yml` with `test.php`'s services and the two test passes (tests/test_container.rs, 12 tests); and TestServiceContainerTest itself (below) |
| Upstream's functional `AppKernel` (`Tests/Functional/app/AppKernel.php`, the kernel being its own `foo` extension, its `getContainerClass()` with the root config's MD5, `kernel.test_case`, `TestDumpExtension`, the bundles of the test case's `bundles.php`) and `AbstractWebTestCase`, with the test cases `TestServiceContainer` (forms, validation, CSRF protection, a mock-file session, `services.yml`) and `MimeType` (symfony/mime installed, `TestBundle` and a tagged `CustomMimeTypeGuesser`), their YAML configuration loaded by the kernel's loader, booted on the classes and internal functions PHP declared, one recording per test case (`scripts/record.sh framework-bundle-functional-kernel`); the booted containers hold PHP's services (but `debug.error_handler_configurator`, see below). `TestBundle`: its `test` extension and configuration (`prepend()`, `CustomConfig`), the `container.build_*` parameters and `CheckTypeDeclarationsPass(true)` | `Tests/Functional/app/AppKernel.php`, `Tests/Functional/AbstractWebTestCase.php`, `Tests/Functional/Bundle/TestBundle/` | tests/test_service_container_test.rs: TestServiceContainerTest (13 of 13), 1 recorded comparison of three kernels (one with debug; tests/functional_app.rs is the kernel, tests/functional_test_bundle.rs the bundle); KernelTestCaseFreshCacheTest (1 of 1: a kernel here dumps no container, so each boot sees the tracked file as it is); MimeTypeGuesserBootTest (1 of 1, and a recorded comparison: booting sets `MimeTypes`' default with the custom guesser); tests/annotated_controller_test.rs: AnnotatedControllerTest (1 of 1: the `AnnotatedController` test case's `#[Route]` controllers answer through a `KernelBrowser`, and the responses and a generated URL are PHP's; its controllers are a declared program). `string_services`: the `slugger` service (`AsciiSlugger`: locale-aware, `slug()` not ported). Psr4RoutingTest is pending (symfony/uid is not fetched) |
| `Console\Application`: the `--env`, `--no-debug` and `--profile` options, `registerCommands()` once (kernel booted, `console.command_loader`, the eager commands of `console.command.ids` without the lazy ones, upstream's `RuntimeException` when one fails), `doRun()` with the kernel's `event_dispatcher`, the `--profile` warnings, `getLongVersion()` with the environment and debug mode, `find()`/`get()`/`all()`/`addCommand()` after registration, `getContainer()`, `reset()` | `Console/Application.php` | ApplicationTest (3 of 13; 7 pending, below; the 3 others are SuggestMissingPackageSubscriber's) |
| `SuggestMissingPackageSubscriber`: the package suggestion added to a `CommandNotFoundException` | `EventListener/SuggestMissingPackageSubscriber.php` | ApplicationTest (3 tests) |
| A booted kernel runs commands: `run_time_classes()` gives the container the classes its console and kernel services need (`EventDispatcher` with its listeners and subscribers, `LazyCommand`, console `ErrorListener`, `DebugHandlersListener`, `Logger`, `NullLogger`, `SuggestMissingPackageSubscriber`) | `Console/Application.php`, `Resources/config/*.php` | tests/micro_kernel_trait.rs `console_application_runs_list_on_a_booted_kernel` (not upstream's: `list` exits 0 and lists the kernel's commands) |
| `Command\CacheWarmupCommand` (`cache:warmup`): the comment and success lines with the environment and debug flag, `--no-optional-warmers`, the kernel's own `warmUp()` when it is `WarmableInterface`, the `cache_warmer` aggregate; a container constructor. Not ported: `Preloader::append()` (no dumped container, so no `.preload.php`) | `Command/CacheWarmupCommand.php` | tests/micro_kernel_trait.rs `cache_warmup_command_warms_a_booted_kernel` against PHP's output (`scripts/record.sh framework-bundle-cache-warmup`). Without `--no-optional-warmers` a kernel with a router fails: `router.cache_warmer` needs the `router` service, whose classes are not ported |
| `Command\CachePoolClearCommand` (`cache:pool:clear`: pools by name through the pool clearer or from the container, clearers called with the cache directory, `--all` over the configured names, `--exclude`, the warning and exit code 1 for a pool that is not cleared, upstream's messages and completion), `CachePoolDeleteCommand`, `CachePoolInvalidateTagsCommand` (over a service locator), `CachePoolListCommand`, `CachePoolPruneCommand` (pools read when it runs); container constructors. Pools and clearers are PHP objects called by method name | `Command/CachePool*Command.php` | Tests/Command: CachePoolClearCommandTest 2 of 2, CachePoolDeleteCommandTest 4 of 4, CachePoolInvalidateTagsCommandTest 6 of 6, CachePruneCommandTest 4 of 4; functional CachePoolClearCommandTest 10 of 10 (its runs compared with PHP's, `data/functional/CachePoolClear.json`) and CachePoolListCommandTest 2 of 2 (the table is not recorded: the recorder's PHP has no intl). The test kernel has `ConsoleBundle` when the recording installs symfony/console, as PHP's kernel has (FrameworkBundle requires it). `Console\Application` asks the kernel for its bundles as upstream does (none overrides `registerCommands()`) |
| `Command\AbstractConfigCommand`, `Command\BuildDebugContainerTrait` and `Command\ConfigDebugCommand` (`debug:config`: the bundle and extension lists, an extension by bundle name or alias with a "Did you mean" guess, the processed or default config with parameters resolved and env placeholders kept or resolved (`--resolve-env`, through the running container's env var processors), a path in it, `--format` txt/yaml/json, the documentation URL, completion); a container constructor. The debug container is always built again; when PHP would read the `.ser` dump (a debug kernel with a fresh `debug.container.dump`), the built container gets what that file holds (env placeholders written back as `%env(NAME)%`, the parameters escaped in a new bag); `compileContainer()` builds on the booted kernel with new bundles instead of a clone | `Command/AbstractConfigCommand.php`, `Command/BuildDebugContainerTrait.php`, `Command/ConfigDebugCommand.php` | functional ConfigDebugCommandTest 19 of 19 (test bundles DefaultConfigTestBundle, ExtensionWithoutConfigTestBundle, ServicesInBuildTestBundle, StatefulEnvVarLoader, VaultEnvVarPrimer in the tests); the json runs, errors and completions are compared with PHP's, with and without debug (`data/functional/ConfigDump.json`) |
| `Command\ConfigDumpReferenceCommand` (`config:dump-reference`: the bundle list, the default configuration of an extension by bundle name or alias as yaml or xml, a path in it (yaml only), the documentation URL, an extension without `getConfiguration()` fails like PHP, completion); a container constructor | `Command/ConfigDumpReferenceCommand.php` | functional ConfigDumpReferenceCommandTest 8 of 8; the runs and completions are compared with PHP's (`data/functional/ConfigDump.json`) |
| `Command\DebugAutowiringCommand` (`debug:autowiring`: the autowirable types and their aliases, `#[Target]` names, decorated and deprecated aliases, the search argument, `--all`, completion); a container constructor. The file links are empty: the class registry keeps no file lines | `Command/DebugAutowiringCommand.php` | functional DebugAutowiringCommandTest 11 of 11 |
| `Command\ContainerLintCommand` (`lint:container`: the container compiled again with `CheckAliasValidityPass` and `CheckTypeDeclarationsPass`, `--resolve-env-vars`); a container constructor. For a debug kernel whose dump is fresh, the builder that upstream unserializes is made again in memory (no `.ser` file) | `Command/ContainerLintCommand.php` | functional ContainerLintCommandTest 2 of 2 (`data/functional/ContainerLint.json` holds the kernels' classes) |
| `Command\ContainerDebugCommand` (`debug:container`: public or hidden services, one service by id (a choice when interactive; ids without backslashes, `@id` alternatives), tags and one tag (a choice for a part of a name), parameters and one parameter, `--types`, `--env-vars` and `--env-var`, `--deprecations`, the deprecation warning and the removed-service note, completion); a container constructor. The choices and the messages go to the error output | `Command/ContainerDebugCommand.php` | functional ContainerDebugCommandTest 22 of 22; the runs that render no title, table or block and the completions are compared with PHP's on three kernels (`data/functional/ContainerDebug.json`; the recorder's PHP has no intl) |
| `Command\RouterDebugCommand` (`debug:router`: all routes, one route by name, the routes whose name contains the argument (a choice when interactive), `--format`, `--raw`, `--sort`, `--method`, `--show-controllers`, `--show-aliases`, completion); a container constructor. `BuildDebugContainerTrait` is not ported: a controller that reflection does not find is not looked up as a service | `Command/RouterDebugCommand.php` | functional RouterDebugCommandTest 10 of 10; the runs that render no table or question and the completions are compared with PHP's (`data/functional/RouterDebug.json`; the recorder's PHP has no intl) |
| `Console\Descriptor\Descriptor` and its `txt`, `json`, `xml` and `md` formats for routes and route collections (the `--method` filter, `--sort`, aliases, controllers with `formatCallable()` and links through a `FileLinkFormatter`); `Console\Helper\DescriptorHelper`. A `Route` subclass is given as a `RouteSubclass` (class name and `compile()`). Reflection is a registry of method locations (`register_method_location`). The container part: parameter bags, a container's services, tags, one service or parameter, definitions, aliases, deprecation logs, priority tags (`getDefaultPriority()`, `#[AsTaggedItem]`), usages and decoration stacks; class descriptions and priorities come from the container's class registry (or the build's, for a definition alone). The env vars of the dumped container (`getContainerEnvVars()`: defaults, `$_ENV`/`$_SERVER`/`getenv()` values, processed values; the `txt` table through the console `Dumper`, the other formats refuse as upstream does). Not ported: the event dispatcher and callable descriptions | `Console/Descriptor/*.php`, `Console/Helper/DescriptorHelper.php` | Tests/Console/Descriptor: TextDescriptorTest 19, JsonDescriptorTest 15, XmlDescriptorTest 15, MarkdownDescriptorTest 15 (all but the event dispatcher and callable tests), against upstream's fixtures (copied to `tests/data/descriptor`) |
| `request_services`, `error_handler`: the constructors a booted kernel needs to handle a request (`symfony_http_kernel::services`, `ControllerResolver` as `ContainerControllerResolver`, `RouterListener` over the `router` service's `matchRequest()`, `RuntimeModeErrorRendererSelector::select()`, whose renderer is made on first use); `Router::match_request()` | `Controller/ControllerResolver.php`, `ErrorHandler/ErrorRenderer/RuntimeModeErrorRendererSelector.php`, `Resources/config/web.php`, `routing.php`, `error_renderer.php` | MicroKernelTraitTest::test; a 404 page in web mode (a not-upstream test). `AbstractController::setContainer()` waits for `AbstractController`; `CliErrorRenderer` (CLI runtime mode) is not ported |
| `serializer_error_renderer`: error-handler's `SerializerErrorRenderer` (here because it needs symfony-serializer and http-kernel's service objects) and its constructor and `getPreferredFormat()` for `serializer.php`'s `error_handler.error_renderer.serializer`; its fallback may be `LazyClosure`'s lazy adapter of `error_renderer.default`. The serializer's `exception` context is a view of the throwable (class, message, code, `HttpExceptionInterface` getters; no `getPrevious()`) | `ErrorRenderer/SerializerErrorRenderer.php` (symfony/error-handler) | SerializerErrorRendererTest (2); the constructor and the lazy fallback (not-upstream tests) |
| The `request_stack` and `url_helper` services: `http_services::register_classes()` (in `run_time_classes()`) gives their constructors; `url_helper`'s context is a `RequestContext` or the router's (`getContext()`) | `Resources/config/services.php` | symfony-twig-bundle `bridge_services_test` (the extension over `url_helper`) |
| The session services (`session_services`: `session.factory`, the `session.storage.factory.mock_file` factory and its `MetadataBag`) and the `clock` service (`clock_services`), in `run_time_classes()`. `KernelBrowser::getSession()` and `loginUser()` (a `UserRef`; the token is a `TestBrowserToken`, set in `security.untracked_token_storage` and serialized in the session) and `Test\TestBrowserToken` (declared to security-core's `unserialize()` and to `SecurityTokenValueResolver`). A recorded kernel with `SecurityBundle` (the security configuration of symfony/ux-live-component's test kernel, `scripts/record.sh framework-bundle-security`) answers a public action, refuses a `#[IsGranted]` action with a `#[CurrentUser]` argument for an anonymous user (401) and answers it for the user `loginUser()` logged in, with PHP's booted services after each request but for one explained difference (a reboot warms up again) | `Resources/config/session.php`, `Resources/config/services.php`, `KernelBrowser.php`, `Test/TestBrowserToken.php` | tests/security_recorded.rs; TestBrowserTokenTest (1) |

## Not ported yet

- `SodiumVault`'s keys and secrets: reading `list.php` and the key and
  secret files (PHP files: refused with a `LogicException`), and what
  needs libsodium's sealed boxes (`generateKeys()`, `seal()`,
  `reveal()`, `remove()`, `rotate()`); SodiumVaultTest's other 12
  tests. `DotenvVault`.

- `Resources/config/routing/*.php`, the bundle's route files.

- PhpConfigReferenceDumpPassTest::testProcessGeneratesExpectedReferenceFile:
  its TestBundle's tree has a boolean root node, which a Rust
  `ConfigurationInterface` cannot return.
- FrameworkExtensionTestCase.
- `FrameworkBundle::considerProfilerEnabled()` (it reads `$GLOBALS['app']`
  and `$_SERVER`), and `boot()`'s `DOCTRINE_DEPRECATIONS` and
  `ErrorHandler` steps (symfony/error-handler is not ported).
- The other functional test cases.
- `Console\Application`: a bundle's deprecated `registerCommands()`
  override (a bundle here is a `BundleInterface`, which has no such
  method; ApplicationTest's 7 legacy tests), the console argument
  resolver, and profiling with `--profile` (no `TraceableCommand` or
  `CliRequest`: with the profiler, the command runs without a profile).
  The version is `Kernel::MAJOR_VERSION.'.'.Kernel::MINOR_VERSION`: there
  is no Composer `InstalledVersions`.
- Everything else in the package.
