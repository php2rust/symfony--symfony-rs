<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony WebProfilerBundle

Private workspace crate: a port of `symfony/web-profiler-bundle` v8.2.3
(`9b77bade`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

| Contract | Source | Evidence |
|---|---|---|
| `NonceGenerator`: 16 random bytes as hex; a random source failure is a `Random\RandomException` | `Csp/NonceGenerator.php` | ContentSecurityPolicyHandlerTest |
| `ContentSecurityPolicyHandler`: nonces from request headers, response headers or new ones; `script-src`/`style-src` directives updated in `Content-Security-Policy` and `-Report-Only` headers, fallback to `default-src`, `'unsafe-inline'` kept when no hash or nonce is there; the header parsed as browsers do (whitespace, name case, first duplicate); `disableCsp()`, `reset()` (`kernel.reset`) | `Csp/ContentSecurityPolicyHandler.php` | ContentSecurityPolicyHandlerTest |
| `WebDebugToolbarListener`: toolbar injected before the last `</body>` of main HTML responses, `X-Debug-Token-Link` header, redirect interception page, flashes of an intercepted redirect kept before the session is saved, nonces of the dumps before the profiler writes them, AJAX `Symfony-Debug-Toolbar-Replace` header, `text/event-stream` responses wrapped with `symfony:debug:*` events | `EventListener/WebDebugToolbarListener.php` | WebDebugToolbarListenerTest, WebDebugToolbarStreamedResponseListenerTest |
| `ProfilerLinkLogListener`: the link to a request's profile written to the log | `EventListener/ProfilerLinkLogListener.php` | ProfilerLinkLogListenerTest (6 of 6) |
| `Configuration`: the `web_profiler` tree (`toolbar` can be enabled, `ajax_replace`, `intercept_redirects`, `excluded_ajax_paths`) | `DependencyInjection/Configuration.php` | ConfigurationTest |
| `TemplateManager`: the panel templates of a profile, `NotFoundHttpException` for an unknown panel, `UnexpectedValueException` for a missing template | `Profiler/TemplateManager.php` | TemplateManagerTest |
| Twig `WebProfilerExtension`: `dumpData()` and `dumpLog()` (`{key}` placeholders replaced by dumps; the dumper header once per output, a new output when the outermost template is left, and after the service's `reset()` in the extension of each thread) | `Twig/WebProfilerExtension.php` | WebProfilerExtensionTest |
| `CodeExtension`: `abbr_class`, `abbr_method`, `format_args`, `format_args_as_text`, `file_excerpt` (PHP files through a `highlight_string()` port with the PHP 8.3+ markup), `format_file`, `format_file_from_text`, `format_log_message`, `file_link`, `file_relative` | `Profiler/CodeExtension.php` | CodeExtensionTest |
| The bundle's views (`Resources/views`, copied to `resources/views`), compiled at build time as `@WebProfiler/...` with `CodeExtension`, `WebProfilerExtension` (`profiler_dump`, `profiler_dump_log`, `profiler_mailer_body`, `profiler_mailer_body_part`, `profiler_mailer_as_string`) and twig-bridge's routing, HTTP kernel and HTTP foundation extensions; `views::ViewsLoader` gives them and the raw `source()` files (`time.js`, the Mermaid build), `views::declare_constants` the PHP constants they read | `Resources/views` | IconTest, MinifyTest, WorkflowPanelTest, MailerPanelTest, MessengerPanelTest, PanelMacroCallsTest, `collector_panels_test` (not upstream) |
| `ProfilerController`: `home`, `panel` (default panel: exception, then dump, then request), `toolbar`, `toolbarStylesheet`, `searchBar`, `searchResults`, `search`, `font` and `open` (only files under the base directory) actions; 404 when the profiler is disabled or the token is not found; CSP nonces, also for the stored dumps. `phpinfo` is a 404 (no PHP runtime), `xdebug` is a 404 (no Xdebug) | `Controller/ProfilerController.php` | ProfilerControllerTest (unit tests and, on the functional kernel, its 14 kernel tests; n/a: `testPhpinfoAction`, `testDownloadFontAction`: the font is a binary file this repository does not keep) |
| `RouterController`: the router panel with the `TraceableUrlMatcher` traces of the profiled request (the router's routes are asked for at the first render, not in the constructor); `ExceptionPanelController`: the exception panel body and stylesheet through `HtmlErrorRenderer` | `Controller/RouterController.php`, `Controller/ExceptionPanelController.php` | RouterControllerTest |
| `WebProfilerBundle`: the bundle (its extension; a warning when it boots in `prod`), its directory the embedded `vendor://symfony/web-profiler-bundle` with the views (compiled templates registered for the container's Twig loaders) and the routing files `Resources/config/routing/profiler.php` and `wdt.php` (ports registered for every routing `PhpFileLoader`); `controller::classes::declare_classes()` gives the controller resolver the controllers' actions (`web_profiler.controller.profiler::panelAction`) | `WebProfilerBundle.php`, `Resources/config/routing/profiler.php`, `Resources/config/routing/wdt.php` | ProfilerControllerTest and RouterControllerTest on `WebProfilerBundleKernel` (`tests/web_profiler_bundle_kernel.rs`, on the classes PHP declared: `scripts/record.sh web-profiler-bundle-functional-kernel`) |
| `WebProfilerExtension` (DI): loads `profiler.php`, and `toolbar.php` when the toolbar or `intercept_redirects` is on (excluded AJAX paths, AJAX replace, mode and intercept parameters), the file link formatter's URL format closure; the service files' ports and every service's constructor (`services::register_classes`), `FileLinkFormatter::generateUrlFormat()` | `DependencyInjection/WebProfilerExtension.php`, `Resources/config/profiler.php`, `Resources/config/toolbar.php` | WebProfilerExtensionTest (DependencyInjection) |

Templates get the profile as http-kernel's `ProfileObject`, with the getters that they call. Panel templates get a collector as an object with `getName()` and the getters the collector declares (`ProfiledCollector::template_methods`). A collector that a storage read back gives the same data (`collector_panels_test`).

The profiler panel of `SecurityBundle` (`@Security/Collector/security.html.twig`) is in `resources/security-views`: it uses this bundle's Twig functions, and only this bundle's profiler shows it.

The font `Resources/fonts/JetBrainsMono.woff2` is a binary file and is not
copied.
