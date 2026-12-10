# Symfony HttpKernel

Private workspace crate; MIT, with Symfony's source copyright retained in
the implementation. This is an unofficial partial port, not a complete
HttpKernel, bundle system or dependency-injection container. It has two
parts: the port of `HttpKernel.php` on HttpFoundation's Request and
Response (modules `http_kernel`, `event`, `controller`, `exception`), and
the earlier typed Axum lifecycle subset (`Kernel<C>`, below), which the
converter fixture still uses. request-lab runs on the port, served by
`symfony-runtime`'s HTTP adapter.

## The HttpKernel port

| Module/API | Source behavior | Evidence | Limits |
|---|---|---|---|
| `http_kernel` | Symfony `HttpKernel` (v8.1.11): `handle()` (request stack push/pop, `kernel.request`, controller and argument resolution, `kernel.controller`, `kernel.controller_arguments`, `kernel.view`, `kernel.response`, `kernel.finish_request`, `kernel.exception` with PHP's status and header rules, `\Error`s passed through unless all throwables are handled, request exceptions as `BadRequestHttpException`, `$catch`), `terminate()`, `terminateWithException()`; a `StreamedResponse`'s callback wrapped to push the request back while it runs; `HttpKernelInterface`, `TerminableInterface`, `KernelEvents` | HttpKernelTest 32 of 37 (5 `n/a`: PHP callable forms and a trace line); 1,500 recorded lifecycles with every listener call (`tests/data/lifecycle.json`) | The kernel is given its argument resolver (`argument_resolver::ArgumentResolver` is the default one); the kernel is an `Arc` (events hand it to listeners) |
| `event` | The kernel events: `KernelEvent`, `RequestEvent`, `ControllerEvent` (controller replacement, `_controller_attributes`), `ControllerArgumentsEvent` (`getNamedArguments()`), `ControllerMetadata`, `ControllerArgumentsMetadata`, `ViewEvent`, `ResponseEvent`, `FinishRequestEvent`, `TerminateEvent`, `ExceptionEvent` | HttpKernelTest; the recorded lifecycles | `evaluate()` (ExpressionLanguage) and `ViewEvent`'s deprecated `controllerArgumentsEvent` property are not ported; attributes match by exact class name |
| `controller` | `ControllerResolverInterface`, `ArgumentResolverInterface`; a controller is a closure with what PHP would reflect: its name, its attributes, and each parameter's name, type, nullability, default, variadic and attributes; the request as a controller argument (`RequestObject`) | HttpKernelTest | PHP callable strings and arrays are resolved by `controller_resolver`; a closure is named `{closure}` unless given a name |
| `controller_resolver` | Symfony `ControllerResolver` (v8.1.11) and the `AsController` attribute: `getController()` for every `_controller` shape (`Class::method`, a class or function name, `[class or object, method]` arrays of any shape, objects, closures, scalars coerced to strings; `false` and the logger's warning when it is missing), `createController()` (the static-method fallback and its `callable` return type), `instantiateController()` (`new $class()` and PHP's errors: missing class, abstract class, interface, trait, private or protected constructor, missing constructor arguments, a constructor that throws), `getControllerError()` (alternatives by `levenshtein()` and `asort()`, `get_class_methods()` order and visibility, `method_exists()` and its `TypeError`s), `checkController()` (`_check_controller_is_allowed`, `allowControllers()` types by `is_a()` and attributes by name, the `@anonymous` class-name rewrite, the `BadRequestException`); `is_callable()` as PHP answers it from outside the class (`__invoke`, `__call`, `__callStatic`, inherited private methods, case-insensitive names, one leading backslash) | ControllerResolverTest 15 of 15; 4,000 recorded scripts (`tests/data/controller_resolver.json`) | Nothing is reflected: the PHP program is declared in a `ClassRegistry` (classes with kind, parent, interfaces, attribute names, methods with visibility, staticness and a `Controller` body; functions; closures as `ClosureObject`s with what reflection reports). Objects of undeclared classes have no methods; PHP's built-in functions and classes other than `stdClass` and `Closure` are unknown; `Closure::bind()`, `bindTo()`, `call()` and `fromCallable()` resolve but throw a `LogicException` when called with enough arguments; the `ArgumentCountError` for constructor arguments names `with_source_file()`'s path (default `vendor/symfony/http-kernel/Controller/ControllerResolver.php`); a closure's private `__construct` exists for `method_exists()`. A method declared with `Method::with_this` runs on the object it is called on (`[$object, 'method']`, an invokable object, a closure made of either, or the instance `Class::method` creates), with reflection still the declared body's (`tests/controller_resolver_this.rs`); a static method has no `$this` |
| `container_controller_resolver` | Symfony `ContainerControllerResolver` (v8.1.11): `instantiateController()` strips leading backslashes, returns the container's entry when it `has()` one, else `new $class()`; an `\Error` from that becomes the `InvalidArgumentException` for a removed id (a DI container's `getRemovedIds()`, `isset()` semantics), for missing constructor arguments (`ArgumentCountError`) or "does neither exist as service nor as class", with the error as previous; any other throwable passes through. Every other rule is the parent's | ContainerControllerResolverTest 21 of 21 (6 own, 15 inherited); 2,000 recorded scripts (`tests/data/container_controller_resolver.json`) with the container's `has()`, `get()` and `getRemovedIds()` calls; seven mutations, each caught | The container is a `psr-container` `ContainerInterface`, or a `DependencyInjectionContainer` (PHP's `instanceof Container`, which adds `getRemovedIds()`); DependencyInjection's `Container` itself is M3 |
| `controller_metadata` | `ArgumentMetadata` (nullability from the type and a `null` default, `getDefaultValue()`'s `LogicException`, `getAttributes()`, `getAttributesOfType()` with `IS_INSTANCEOF`), `ArgumentMetadataFactory` | ArgumentMetadataTest 5 of 5, ArgumentMetadataFactoryTest 11 of 12 (1 `n/a`: reflection of a missing attribute class) | The factory reads the declared parameters, not reflection; `IS_INSTANCEOF` knows the `ValueResolver` hierarchy only |
| `argument_resolver` | `ArgumentResolver` (each argument offered to the value resolvers in order, near misses as reasons, `#[ValueResolver]` pinning a named resolver or disabling one by class or key, the at-most-one-value rule, upstream's messages), `ValueResolverInterface`, the `ValueResolver` attribute | ArgumentResolverTest 27 of 33 (1 `n/a`: a Request subclass; 5 pending: sessions); 4,000 recorded scripts (`tests/data/argument_resolver.json`) | Named resolvers are a `NamedResolvers` list in place of a service container |
| `value_resolver` | The default value resolvers: `RequestAttributeValueResolver` (route parameters coerced to `string`, `bool`, `int`, `float` as PHP's coercive mode does, else a 404), `RequestValueResolver` (with its near miss), `SessionValueResolver`, `DefaultValueResolver`, `VariadicValueResolver` | RequestAttributeValueResolverTest 10 of 10, RequestValueResolverTest 5 of 6 (1 `n/a`: a Request subclass); the recorded scripts | Sessions are not ported, so `SessionValueResolver` never resolves (SessionValueResolverTest pending); PHP's deprecation for a fractional float given to `int` is not reproduced |
| `router_listener` | Symfony `RouterListener` (v8.1.11): `onKernelRequest()` (the routing context from the request, an `UnexpectedValueException` as `BadRequestHttpException`, routing skipped when `_controller` is set, `matchRequest()` before `match()`, the `Matched route` log, `_route_mapping` with PHP's array and string offset rules, `_route_params`, `NotFoundHttpException` and `MethodNotAllowedHttpException` with upstream's messages), `onKernelFinishRequest()` (the parent's context restored after a sub-request, or recomputed without an event), `onKernelException()` (the welcome page in debug mode when no route is configured), `getSubscribedEvents()`; `UrlMatcherInterface` and `RequestMatcherInterface`, implemented by routing's `UrlMatcher` and `RedirectableUrlMatcher` | RouterListenerTest 10 of 11 (1 pending: ValidateRequestListener and ErrorListener); 2,000 recorded scripts (`tests/data/router_listener.json`) | The context is a shared `Handle<RequestContext>`; routing's matchers keep theirs by value, so the listener is given one; PHP's warnings on odd mappings are not reproduced; the welcome page's project directory uses `/` |
| `response_listener` | Symfony `ResponseListener` (v8.1.11): for the main request only, the kernel's charset when the response has none, `Content-Language` from the request's locale when enabled (not for informational or empty responses, nor over an existing header), `Vary: Accept-Language` added when `_vary_by_language` is truthy, then `Response::prepare()`; `getSubscribedEvents()` | ResponseListenerTest 7 of 7; 1,500 recorded scripts (`tests/data/response_listener.json`); six mutations of the rules, each caught | — |
| `controller_attributes_listener`, `controller_attribute_event` | Symfony `ControllerAttributesListener` (v8.1.11): `beforeController()` on `kernel.controller` and `kernel.controller_arguments` (a `ControllerAttributeEvent` named `<event>.<attribute class>` for each attribute with listeners, in order, the attributes read again when a listener changes the controller, the swap-loop `\LogicException`), `afterController()` on `kernel.view`, `kernel.response`, `kernel.exception` and `kernel.finish_request` (the controller metadata's attributes in reverse order); `ControllerAttributeEvent` (`isPropagationStopped()` when the kernel event stops or its controller changes) | ControllerAttributesListenerTest 9 of 9 | An attribute's hierarchy is its class, then the configured classes it is an instance of (PHP lists parents before interfaces); a kernel event that is not a controller event is moved into the attribute event and back after the dispatch; `evaluate()` (ExpressionLanguage) is not ported |
| `locale_listener`, `locale_aware_listener` | Symfony `LocaleListener` (v8.1.11): `setDefaultLocale()` (the request's default locale and the router context's `_locale`), `onKernelRequest()` (the `_locale` attribute, else with `useAcceptLanguageHeader` the preferred language among the enabled locales and `_vary_by_language`), `onKernelFinishRequest()` (the parent request's locale or the default one back in the router context); the enabled locales start with the default one, without empty values or duplicates. `LocaleAwareListener`: the request's locale given to each locale-aware service (its default locale when `setLocale()` throws `\InvalidArgumentException`), the locales the listener set restored after a sub-request, the default locale without a parent request | LocaleListenerTest 19 of 19, LocaleAwareListenerTest 8 of 8 | The router is a `RequestContextAwareInterface` (its shared context); locale-aware services are PHP objects called by method name; a Symfony `Exception\InvalidArgumentException` counts as `\InvalidArgumentException` |
| `validate_request_listener`, `disallow_robots_indexing_listener`, `add_request_formats_listener` | Symfony `ValidateRequestListener` (the main request's client IPs when proxies are trusted, and its host), `DisallowRobotsIndexingListener` (`X-Robots-Tag: noindex` when the response has none), `AddRequestFormatsListener` (the configured formats set on each request) (v8.1.11), with their subscribed events and priorities | ValidateRequestListenerTest 1 of 1, DisallowRobotsIndexingListenerTest 1 of 1, AddRequestFormatsListenerTest 3 of 3 | The formats are this thread's, as `Request`'s static formats |
| `controller_reference`, `fragment` | Symfony `ControllerReference` (a PHP object, as Twig's `controller()` returns it), `FragmentRendererInterface`, `RoutableFragmentRenderer` (`/_fragment` until `setFragmentPath()`), `FragmentUriGenerator` (the request's `_format` and `_locale` forwarded, the attributes in a `_path` query parameter, `checkNonScalar()` in strict mode, signed with a `UriSigner`, absolute or the path only), `FragmentHandler` (`ignore_errors` from `debug`, upstream's messages, a non-successful response as a `RuntimeException` with an `HttpException` as previous, streamed responses sent), `LazyLoadingFragmentHandler` (`FragmentHandler::lazy_loading`: the renderer taken from a PSR-11 container once), `InlineFragmentRenderer` (the sub-request: cookies, server values, headers but not `If-Modified-Since`/`If-None-Match`, the session, `_format`, a non-default locale, `_stateless`, `_check_controller_is_allowed`, a reference's attributes as objects; on an `\Exception`, `kernel.exception` when errors are ignored, the output buffers closed, `alt`), `HIncludeFragmentRenderer` (the `<hx:include>` tag, default content or template, `id` and `attributes`) | FragmentHandlerTest 4 of 4, LazyLoadingFragmentHandlerTest 1 of 1, RoutableFragmentRendererTest 4 of 4, InlineFragmentRendererTest 20 of 20, HIncludeFragmentRendererTest 6 of 6 | Twig is a `TemplateEngine` (`exists()`, `render()`), so this crate does not depend on it; `htmlspecialchars()` is UTF-8's. `http_build_query()` of an object is a `LogicException`. The ESI and SSI renderers need the HTTP cache's surrogates, which are not ported |
| `http_cache::sub_request_handler` | Symfony `SubRequestHandler` (v8.1.11): the untrusted forwarded headers removed, the client IPs set as `Forwarded`/`X-Forwarded-For` values with the global trusted header set, `REMOTE_ADDR` as `127.0.0.1`, which is trusted while the kernel handles the request; the trusted proxies restored after | SubRequestHandlerTest 4 of 4 | The rest of `HttpCache` is not ported |
| `exception` | `HttpException` with `fromStatusCode()`, its 16 subclasses (`Allow`, `Retry-After`, `WWW-Authenticate` headers), `ControllerDoesNotReturnResponseException`, PHP's built-in throwables; `instance_of()` for the kernel's `\Error`, `RequestExceptionInterface` and `HttpExceptionInterface` checks | HttpExceptionTest and its 16 subclass tests, 86 of 86 | Routing's exceptions answer `instance_of()` too. A throwable is an `Arc` (`===` by identity); other Rust errors count as `\Exception`; `ControllerDoesNotReturnResponseException`'s file, line and trace are not set |
| `bundle` | Symfony `Bundle` (v8.1.11): name from the class, namespace, path (the class file's directory), the container extension `<Namespace>\DependencyInjection\<Name>Extension` made once and checked against the underscored bundle name (a `\LogicException` otherwise, not remembered), the deprecated `registerCommands()`; `AbstractBundle` (the DependencyInjection component's, with a namespace); `BundleAdapter`; `BundleInterface` | Upstream BundleTest (4 of 5); 14 bundle classes, 2 adapters recorded from PHP (`scripts/record.sh http-kernel-bundle`) | A subclass is a Rust type (`BundleSubclass`), wrapped with its class name; PHP's `class_exists()` + `new` of the extension class is the subclass's `create_container_extension()` (none by default). testBundleAsCompilerPass needs a bundle that is a compiler pass |
| `kernel` | Symfony `Kernel` (v8.1.11) over the DependencyInjection component's `AbstractKernel`: `boot()` (bundles and container once, the bundles' container and `boot()`; on an already booted kernel the `services_resetter` between main requests and the debug start time), `reboot()` into a warm-up directory, `shutdown()`, `handle()` (the `http_cache` service for main requests, else `http_kernel`, booting first), `terminate()` (through a terminable `http_cache`, else the HTTP kernel if it is terminable), the `Kernel` dirs and `getCharset()`, `BundleAdapter` for non-HttpKernel bundles, `kernel.charset` and the bundles' namespaces in the parameters, the `cache_warmer` and a `WarmableInterface` kernel's `warmUp()`, `SHELL_VERBOSITY` in debug, `kernel.trusted_hosts`/`trusted_proxies`/`trusted_headers`; `KernelInterface`, `RebootableInterface`, the `VERSION` constants | Upstream KernelTest 31 of 44 (1 `n/a`: an anonymous kernel class; 12 pending, below) | An application kernel is a Rust type (`KernelSubclass`) whose methods default to upstream's, under `AbstractKernel` (`AppKernel`). The container is built in memory on each boot of a kernel without one: nothing is dumped, so there is no build lock, no fresh-cache check that skips the warmers, and no preload file. Services called as HTTP kernels are `HttpKernelObject`s. Pending: the dump and cache tests (7), a kernel that is an extension or a compiler pass (2), the services resetter (needs `IteratorArgument` services, 2), `HttpCache` (1) |
| `cache_warmer` | Symfony `CacheWarmerAggregate` (v8.1.11): the warmers (an iterable), `enableOptionalWarmers()`, `enableOnlyOptionalWarmers()`, `warmUp()` (optional warmers skipped or run alone, the build directory passed on, each warmer's duration through the `$io` in debug, the files and classes to preload: each once, without directories or missing files of the cache or build directory), in debug the deprecations collected and written to `<buildDir or cacheDir>/<class>Deprecations.log` under a lock (a corrupted log is rewritten); the `CacheWarmerInterface` and `WarmableInterface` names | CacheWarmerAggregateTest 10 of 10 | Warmers are objects called by method name; a logged deprecation's file, line and trace are `""`, 0 and `[]` |
| `cache_clearer` | Symfony `CacheClearerInterface`, `ChainCacheClearer` (each clearer's `clear($cacheDir)`), `Psr6CacheClearer` (`hasPool()`, `getPool()` and `clearPool()` with upstream's `InvalidArgumentException`, `clear()` of every pool) (v8.1.11), with their constructors for a container's class registry (`register_classes()`) | ChainCacheClearerTest 1 of 1, Psr6CacheClearerTest 3 of 3 | Pools and clearers are objects called by method name |
| `dependency_injection` | `ConfigurableExtension` (`load()` processes the configs with `getConfiguration()` and hands the result to `loadInternal()`; a `TypeError` without a configuration), the deprecated `Extension` and `MergeExtensionConfigurationPass` (deprecation on first use, as PHP on file load) | Upstream MergeExtensionConfigurationPassTest (2 of 2); 5 load scenarios, the deprecations and 3 pass runs recorded from PHP | The `TypeError` message stops before PHP's ", called in <file> on line <n>" |
| `dependency_injection` compiler passes | `RegisterControllerArgumentLocatorsPass` (one service locator per controller action from explicit tag arguments, bindings, `#[Autowire]`/`#[AutowireCallable]`/`#[Target]` attributes or the argument's type; errored definitions for non-existent types, with the "use statement" hint; public aliases; `allowControllers` on `controller_resolver`), `RemoveEmptyControllerArgumentLocatorsPass`, `ControllerArgumentValueResolverPass` (priority order, named resolvers, `TraceableValueResolver` in debug with a stopwatch), `FragmentRendererPass`, `LoggerPass`, `RegisterLocaleAwareServicesPass`, `ControllerAttributesListenerPass` (the `kernel.controller_attribute_listener` services by kernel event, as the listener's configuration) | Upstream RegisterControllerArgumentLocatorsPassTest 26 of 30, RemoveEmptyControllerArgumentLocatorsPassTest 2 of 2, ControllerArgumentValueResolverPassTest 5 of 5, FragmentRendererPassTest 2 of 2, LoggerPassTest 5 of 6, RegisterLocaleAwareServicesPassTest 2 of 2, ControllerAttributesListenerPassTest 2 of 2 | Classes, methods and parameters come from the container's class registry. `LoggerPass` takes `PHP_SAPI` as an argument (`cli` by default). Pending: the 5 tests that create `ServiceLocator` or `ServicesResetter` services after compiling |
| `log::Logger` | Symfony `Logger` (v8.1.11): minimum level from the argument or `SHELL_VERBOSITY`, output to `error_log()` (standard error), a file path or a writer, the default formatter with `{placeholder}` replacement (objects, dates, `[object Class]`, `[type]`), upstream's `InvalidArgumentException`s; `enableDebug()`, `getLogs()`, `countErrors()`, `clear()`; a container class | LoggerTest (11 of 12; 1 n/a: PHP's `error_log` ini setting) | A container-built logger does not read its `request_stack` argument |
| `http_kernel_browser` | Symfony `HttpKernelBrowser` (v8.1.11): redirects not followed by default, `catchExceptions()`, `doRequest()` (the kernel's `handle()` as a main request, the content sent into an `ob_start()` capture before a terminable kernel's `terminate()`), `filterRequest()` (`Request::create()` from the browser's request, `Accept` removed without `HTTP_ACCEPT`, `filterFiles()`: test `UploadedFile`s, `UPLOAD_ERR_INI_SIZE` above `getMaxFilesize()`), `filterResponse()` (the content already sent, else captured; status; all headers with the cookies as `Set-Cookie`) | HttpKernelBrowserTest 10 of 11 (1 `n/a`: `getScript()`) | The browser is browser-kit's `AbstractBrowser<HttpKernelBrowser>` (`HttpKernelBrowser::browser()`); the kernel is an `HttpKernelObject`. The capture takes the response's echoes out of http-foundation's recorded output and keeps `flush()` from the SAPI's hook. No insulated requests (`getScript()`) |
| `debug_handlers_listener` | Symfony `DebugHandlersListener` subscribed to `kernel.request` and `console.command` (2048); `configure()` runs once; a container class | Used by a booted FrameworkBundle kernel | The error handler is not set (symfony/error-handler is not ported); DebugHandlersListenerTest pending |

Requests, responses and the two controller events are object handles
(php-value `Handle<T>`): the kernel, the request stack and listeners see
the same objects, as in PHP. Listeners are the EventDispatcher's; a
listener downcasts the `&mut dyn EventObject` it is given. The lifecycle
vectors are recorded by `scripts/record.sh http-kernel-lifecycle`
(`oracle/recorders/http_kernel_lifecycle.php`), the RouterListener
vectors by `scripts/record.sh http-kernel-router-listener`, the
ArgumentResolver vectors by `scripts/record.sh http-kernel-argument-resolver`,
the ControllerResolver vectors by `scripts/record.sh
http-kernel-controller-resolver`, the ContainerControllerResolver vectors
by `scripts/record.sh http-kernel-container-controller-resolver` (the same
recorder with `CR_MODE=container`).

`resources/welcome.html` is upstream's `Resources/welcome.html.php`
rendered in the oracle (`scripts/record.sh http-kernel-welcome`), with
placeholders for the hue and the project directory. Its icons are from
Tabler Icons (MIT, Paweł Kuna); see `resources/LICENSE-tabler-icons`.

## The typed Axum lifecycle subset

The first concrete add-on is the demo's existing security-header policy.
It now implements `Listener<C>::response`, keeping startup-built CSP hashes,
the feed's separate policy and the rule that existing headers win. It runs
around Axum's `Next` target, covering static files as well as dynamic pages.
The demo's controller errors, firewall and session finalization retain their
existing application-specific handling inside that target.

The request lab used this subset until it moved to the HttpKernel port
(M2-A, `docs/milestones/m2-a-axum-adapter-request-lab.md`); the converter
fixture is its remaining user.

```rust
use axum::{body::Body, extract::Request, response::IntoResponse};
use symfony_http_kernel::{Kernel, Listener, ResponseEvent, Exception};

struct Headers;
impl<C> Listener<C> for Headers {
    fn response(&self, event: &mut ResponseEvent<'_>) -> Result<(), Exception> {
        event.response.headers_mut().entry("x-content-type-options")
            .or_insert(axum::http::HeaderValue::from_static("nosniff"));
        Ok(())
    }
}

# async fn example() -> Result<(), Exception> {
let mut kernel = Kernel::default();
kernel.add_listener(0, Headers);
let response = kernel.handle(
    Request::new(Body::empty()),
    |_| Ok(()),
    |_, ()| async { Ok("hello".into_response()) },
).await?;
assert_eq!(response.headers()["x-content-type-options"], "nosniff");
# Ok(())
# }
```

| Contract | Source | Evidence |
|---|---|---|
| Request event before resolution; early response skips resolution and invocation but runs response hooks | `HttpKernel::handleRaw`, `RequestEvent::setResponse` | Selected upstream early-response test and focused lifecycle test |
| Mutable typed controller target after resolution and before asynchronous invocation | `ControllerEvent::setController` | Replacement and body-preservation test |
| Response modification or replacement, including early and handled-error responses | `HttpKernel::filterResponse`, `ResponseEvent` | Selected upstream response-listener test and focused lifecycle test |
| Explicit failures from request, resolver, controller hooks, invocation or response filtering enter exception hooks | `HttpKernel::handle`, `handleThrowable` | Stage-by-stage failure test |
| Exception replacement; setting a response stops that event | `ExceptionEvent`, `RequestEvent` | Replacement/propagation test |
| A non-HTTP exception (`Exception::from_throwable`) reaches exception listeners as a 500 that they can downcast, as `ExceptionEvent::getThrowable()` allows; `is_http()` is `instanceof HttpExceptionInterface` | `HttpKernel::handleThrowable`, `ExceptionEvent::getThrowable` | Throwable-inspection test; converter fixture's 422 case |
| A successful exception response inherits the failure's status and headers unless custom codes are allowed; redirects and existing error responses keep their status | `HttpKernel::handleThrowable` | Upstream handling, redirection, HTTP exception and custom-status tests |
| Failure in exception listeners propagates; failure filtering an already handled error does not recursively dispatch exceptions | `HttpKernel::handleThrowable` | Stage failure test |
| Higher priorities first; ties retain registration order; stop affects only its event | `EventDispatcher::sortListeners`, `callListeners` | Priority/order and per-event propagation tests |

The source is the pinned (v8.1.11) Symfony HttpKernel commit
`460658504e26a2794aa614b4fbe6cf9bac2076fe`. Ten supported methods from its
[`Tests/HttpKernelTest.php`](https://github.com/symfony/http-kernel/blob/460658504e26a2794aa614b4fbe6cf9bac2076fe/Tests/HttpKernelTest.php)
retain their names and relevant assertions in `tests/lifecycle.rs`.
Six additional tests cover the Rust integration boundaries, including
HttpFoundation's surprising `isRedirect()` classification: 201 is retained,
whereas 300 and 304 are not. This follows `Response.php`, not a generic
300-399 status test.

Listeners are synchronous, `Send + Sync`, registered and sorted at startup.
Each registration has one priority; register separate listeners when different
hooks need different priorities. There is no listener mutation or sorting
during a request. Propagation state is local to each event. Controllers own
the request and may consume its streaming body; the kernel never reads it.
Response and exception listeners receive a metadata snapshot from before
invocation, including changes made by earlier hooks. Mutations inside the
controller are not reflected back into that snapshot.

Only explicit `Exception` results are handled. Panics are not caught, internal
error details are never rendered automatically, and unhandled failures return
to the application. The demo logs them and uses a generic 500; the lab renders
only its intentionally public fixed example error. Hook code must keep
blocking I/O out of the request thread.

Not implemented: subrequests, a request stack, argument reflection/resolution,
`kernel.view`, finish/terminate events, PHP output buffering, streamed-response
stack restoration, a `catch=false` switch, async listeners, service discovery,
YAML configuration or bundle loading. Axum remains responsible for transport
and HTTP response preparation; the lab retains its explicit HEAD-body rule.

The port depends on the workspace's php-value, symfony-http-foundation,
symfony-event-dispatcher and symfony-deprecation-contracts; base64 and
serde_json are test dependencies. No new registry dependency. Run
`cargo test -p symfony-http-kernel` or the workspace's ordinary
formatting, Clippy and test commands.
