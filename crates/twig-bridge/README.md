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
| `AppVariable`: the request (`getRequest()`), the session (`getSession()`) and its flash messages (`getFlashes()` for all, one or several types, `[]` without a request, a session or a flash bag), the environment, the debug flag, the enabled locales (empty values filtered out), the current route and its parameters; each getter's `RuntimeException` when its service or value was not set. As a PHP object (the `app` global of templates), the getters of values, `app.request` (a `RequestObject`: getters and copies of its bags) and the setters a container calls (`setRequestStack()` takes the `request_stack` service, a `RequestStackObject`) | `AppVariable.php` | AppVariableTest (21 of 29; the token, user and locale tests wait for symfony/security-core and `LocaleSwitcher`) |
| `HttpFoundationExtension`: `absolute_url()` and `relative_path()`, from HttpFoundation's `UrlHelper` | `Extension/HttpFoundationExtension.php` | HttpFoundationExtensionTest 5 of 5 |
| `HttpKernelExtension` and `HttpKernelRuntime`: `render()` (the `strategy` option, `inline` by default), `render_*()`, `fragment_uri()` (a `LogicException` without a fragment URI generator) on HttpKernel's `FragmentHandler`, and `controller()`, which makes a `ControllerReference` | `Extension/HttpKernelExtension.php`, `Extension/HttpKernelRuntime.php` | HttpKernelExtensionTest 4 of 4 (on the runtime's methods; Twig-rs compiles templates at build time) |
| `RoutingExtension`: `path()` and `url()` (relative path, network path), from Routing's URL generator, and `isUrlGenerationSafe()`, which marks the URL safe for HTML when it has at most one constant query parameter; arguments of the wrong type are PHP's `TypeError` | `Extension/RoutingExtension.php` | RoutingExtensionTest 1 of 1 (13 templates) |
| `UndefinedCallableHandler`: `onUndefinedFilter()` and `onUndefinedFunction()` for every name of upstream's tables and for unknown names: `false` (`None`), the `SyntaxError` naming the package to install (`symfony/twig-bundle` when the package is installed) or the option to enable under symfony/symfony, and webpack-encore-bundle's functions returning `''`. What PHP asks of the install, `FullStack` and Composer's installed packages, the caller gives (`Install`) | `UndefinedCallableHandler.php` | `handler_profiler.json`: every name, with the demo's packages and with `FullStack` |
| `ProfilerExtension`: Twig's `ProfilerExtension` (the profile tree, its node visitor named after this class) with a stopwatch event of category `template` for each template profile, stopped when it is left | `Extension/ProfilerExtension.php` | `handler_profiler.json`: an `enter()`/`leave()` series with and without a `Stopwatch` (profile tree, events, periods) |
| `service`: Twig as container services, usable from any thread (not upstream's). `EnvironmentObject` (`Twig\Environment`) records the constructor's loader and options and `addExtension()`, `addGlobal()`, `addRuntimeLoader()`, `setLexer()`, configurators; each thread builds its own `Environment` from that record. `render()`, `load()`, `createTemplate()` (strings compiled at build time, twig-rs T035), `getLoader()`, `getCache()`/`setCache()`, `getGlobals()`, `resetGlobals()`, `hasExtension()`, `isDebug()`, `isStrictVariables()`, `getCharset()`; `addExtension()` after a build is upstream's `LogicException`. `FilesystemLoaderObject` (`addPath()`, `prependPath()`, `setPaths()`, `getPaths()`, `getNamespaces()`, `exists()`, upstream's `LoaderError`s) finds the compiled template of a file among the sets registered with `register_templates()`. Paths under `vendor://` (files compiled into the program) are kept and listed by `getPaths()` but hold no template. `ExtensionObject`, `RuntimeObject`, `LexerObject`, `RuntimeLoaderObject` make their Twig counterparts on each thread (`RuntimeObject::with_object()` also answers the PHP methods of a shared object, for a runtime that other services call); `ContainerRuntimeLoader` gets runtimes from a PSR-11 container | none | `service_test` (10: file and namespaced templates, globals, runtimes, `createTemplate()`, loader errors, three threads) |
| `TranslationExtension`: the `trans` filter (a message or a `TranslatableInterface`; `%count%` from the count argument; upstream's `TypeError`s and `InvalidArgumentException`s) and the `t()` function (a `TranslatableMessage`), from the translator given or a default `TranslatorTrait` one. Its `trans` and `trans_default_domain` tags and node visitors are not ported yet | `Extension/TranslationExtension.php` | `translation_extension_recorded` (12 tests, 21 cases recorded from PHP: `scripts/record.sh twig-bridge-translation`); TranslationExtensionTest stays pending (it needs the tags and `Translator`) |

The vectors come from PHP on the demo's install (`scripts/record.sh
twig-bridge-handler`). Upstream has no tests for these two classes.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `app.session`, `app.token`, `app.user`, `app.locale` in templates | The session, token, user and locale | Not available to templates (the method does not exist on `app`); `app.session` is a Rust method | The session is not a PHP value yet; security-core and `LocaleSwitcher` are not ported |
| `app.request` in templates | The `Request` object: every method and public property | A `RequestObject`: `getLocale()`, `getDefaultLocale()`, `getMethod()`, `getPathInfo()`, `getRequestUri()`, `getUri()`, `getHost()`, `getScheme()`, `getSchemeAndHttpHost()`, `getBaseUrl()`, `getQueryString()`, `getClientIp()`, `isXmlHttpRequest()`, and the `attributes`, `request`, `query`, `cookies` bags as copies (`get()`, `has()`, `all()`, `keys()`, `count()`) | Templates read these; the other methods wait for a use |
| `UndefinedCallableHandler`'s install checks | `class_exists(FullStack::class)` and `InstalledVersions::isInstalled()` at run time | The caller's `Install` | There is no Composer autoloader at run time; the converter reads the lock file at build time |
