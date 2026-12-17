# Symfony WebProfilerBundle

Private workspace crate: a port of `symfony/web-profiler-bundle` v8.1.9
(`481a6d4b`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

| Contract | Source | Evidence |
|---|---|---|
| `NonceGenerator`: 16 random bytes as hex; a random source failure is a `Random\RandomException` | `Csp/NonceGenerator.php` | ContentSecurityPolicyHandlerTest |
| `ContentSecurityPolicyHandler`: nonces from request headers, response headers or new ones; `script-src`/`style-src` directives updated in `Content-Security-Policy` and `-Report-Only` headers, fallback to `default-src`, `'unsafe-inline'` kept when no hash or nonce is there; `disableCsp()` | `Csp/ContentSecurityPolicyHandler.php` | ContentSecurityPolicyHandlerTest |
| `WebDebugToolbarListener`: toolbar injected before the last `</body>` of main HTML responses, `X-Debug-Token-Link` header, redirect interception page, flash bag kept, dump collector nonce, AJAX `Symfony-Debug-Toolbar-Replace` header, `text/event-stream` responses wrapped with `symfony:debug:*` events | `EventListener/WebDebugToolbarListener.php` | WebDebugToolbarListenerTest, WebDebugToolbarStreamedResponseListenerTest |
| `Configuration`: the `web_profiler` tree (`toolbar` can be enabled, `ajax_replace`, `intercept_redirects`, `excluded_ajax_paths`) | `DependencyInjection/Configuration.php` | ConfigurationTest |
| `TemplateManager`: the panel templates of a profile, `NotFoundHttpException` for an unknown panel, `UnexpectedValueException` for a missing template | `Profiler/TemplateManager.php` | TemplateManagerTest |
| Twig `WebProfilerExtension`: `dumpData()` and `dumpLog()` (`{key}` placeholders replaced by dumps; the dumper header once per output, a new output when the outermost template is left) | `Twig/WebProfilerExtension.php` | WebProfilerExtensionTest |
| `CodeExtension`: `abbr_class`, `abbr_method`, `format_args`, `format_args_as_text`, `file_excerpt` (PHP files through a `highlight_string()` port with the PHP 8.3+ markup), `format_file`, `format_file_from_text`, `format_log_message`, `file_link`, `file_relative` | `Profiler/CodeExtension.php` | CodeExtensionTest |
| The bundle's views (`Resources/views`, copied to `resources/views`), compiled at build time as `@WebProfiler/...` with `CodeExtension`, `WebProfilerExtension` (`profiler_dump`, `profiler_dump_log`, `profiler_mailer_body`, `profiler_mailer_as_string`) and twig-bridge's routing, HTTP kernel and HTTP foundation extensions; `views::ViewsLoader` gives them and the raw `source()` files (`time.js`, the Mermaid build) | `Resources/views` | IconTest, MinifyTest, WorkflowPanelTest, MailerPanelTest |
| `ProfilerController`: `home`, `panel` (default panel: exception, then dump, then request), `toolbar`, `toolbarStylesheet`, `searchBar`, `searchResults`, `search`, `font` and `open` (only files under the base directory) actions; 404 when the profiler is disabled or the token is not found; CSP nonces. `phpinfo` is a 404 (no PHP runtime), `xdebug` is a 404 (no Xdebug) | `Controller/ProfilerController.php` | ProfilerControllerTest (unit tests) |
| `RouterController`: the router panel with the `TraceableUrlMatcher` traces of the profiled request (the router's routes are asked for at the first render, not in the constructor); `ExceptionPanelController`: the exception panel body and stylesheet through `HtmlErrorRenderer` | `Controller/RouterController.php`, `Controller/ExceptionPanelController.php` | none yet (the functional kernel tests) |
| `WebProfilerExtension` (DI): loads `profiler.php`, and `toolbar.php` when the toolbar or `intercept_redirects` is on (excluded AJAX paths, AJAX replace, mode and intercept parameters), the file link formatter's URL format closure; the service files' ports and every service's constructor (`services::register_classes`), `FileLinkFormatter::generateUrlFormat()` | `DependencyInjection/WebProfilerExtension.php`, `Resources/config/profiler.php`, `Resources/config/toolbar.php` | WebProfilerExtensionTest (DependencyInjection) |

Panel templates get a collector as an object with `getName()` and the getters the collector declares (`ProfiledCollector::template_methods`): the workflow and mailer collectors' so far.

The font `Resources/fonts/JetBrainsMono.woff2` is a binary file and is not
copied.
