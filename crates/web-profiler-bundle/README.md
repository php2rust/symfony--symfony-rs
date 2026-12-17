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

The Twig templates of the bundle are not compiled yet: the listener renders
`@WebProfiler/Profiler/toolbar_js.html.twig` through the
`TemplateRenderer` it is given, and the Twig functions of
`WebProfilerExtension` (`profiler_dump`, `profiler_dump_log`,
`profiler_mailer_*`) come with the compiled templates.
