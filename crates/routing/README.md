# Symfony routing subset

Private workspace crate used by both the demo and request-lab. This is a
typed subset, not a complete port of Symfony Routing. MIT; Symfony source
and tests copyright Fabien Potencier. See the repository LICENSE. This is
unofficial and is not affiliated with or endorsed by Symfony.

| Contract | Source / evidence |
|---|---|
| Registered route order, captures and method matching | `Matcher/UrlMatcher.php`; selected upstream tests |
| HEAD matching GET, explicit HEAD routes, ordered unique Allow values | Same source and method assertions; PHP vectors |
| Safe-method slash redirects, raw encoding and fallback precedence | `Matcher/RedirectableUrlMatcher.php`; selected upstream tests and PHP vectors |
| Positive signed 64-bit controller ids, ASCII slugs, nonempty segments | Existing demo constraints; original demo routing assertions and request-lab HTTP test |
| Application predicates, e.g. allowed locales | Typed `Requirement::Custom`; demo registrations |
| Path/query escaping | Existing `Generator/UrlGenerator.php` subset extracted without changing its algorithms; demo encoding assertions |
| `route::Route`: path/host normalization, inline `{!name:argument.path<requirement>?default}` settings, `_route_mapping`, requirement anchors and the empty-requirement error, lowercased schemes, uppercased methods, options with `compiler_class`, the `_locale` rule for localized routes, `__serialize()` / `__unserialize()` with its type errors and Stringable refusal | `Route.php`; RouteTest 24 of 24; 2,000 generated routes, 1,000 requirements and 131 `unserialize()` payloads recorded from PHP 8.4.27 (`tests/data/route.json`) |
| `route_compiler::RouteCompiler`: static prefix, path and host regex, tokens and variables, separators and possessive quantifiers, optional trailing variables, `!` important variables, the `utf8` option and its errors, `_locale` substitution, capturing-group rewriting, name errors | `RouteCompiler.php`, `RouteCompilerInterface.php`; RouteCompilerTest 10 of 10; the recorded routes' `compile()` |
| `compiled_route::CompiledRoute` accessors and serialization | `CompiledRoute.php`; CompiledRouteTest 2 of 2 |
| `route_collection::RouteCollection`: replacement by name, priorities, aliases with circular-reference and deprecation handling, remove, `addCollection()`, `addPrefix()`, `addNamePrefix()` (canonical routes, local and external aliases), bulk setters, resources (`config` feature) | `RouteCollection.php`, `Alias.php`; RouteCollectionTest 24 of 24; 300 recorded collection scripts |
| `request_context::RequestContext`: constructor defaults, base URL without trailing slashes, uppercased method, lowercased host and scheme, ports, query string (null is `''`), parameters, `isSecure()`, `fromUri()` (URIs with a backslash before `?`/`#`, an end byte up to space, or CR/LF/tab read as `''`; the path as base URL; a port for the scheme it names, compared before lowercasing). `fromRequest()` on HttpFoundation's Request (borrowed mutably, since its getters cache): the setters in upstream's order, the port and `QUERY_STRING` coerced as `int` and `?string` arguments or PHP's `\TypeError`, a Request exception passed on as `Class::HttpFoundation`. HttpFoundation's `UrlContextProvider`, the context `UrlHelper` reads. `RequestContextAwareInterface` (`get_context()` gives the shared `Handle<RequestContext>`; http-kernel's listeners and messenger's `RouterContextMiddleware` use it) | `RequestContext.php`, `RequestContextAwareInterface.php`; HttpFoundation's UrlHelperTest 10 of 10 (`tests/url_helper_test.rs`); RequestContextTest 17 of 18 (1 `n/a`); 3,000 `fromUri()` and 10 `setBaseUrl()` calls recorded (`tests/data/request_context.json`); `fromRequest()` on 3,538 recorded requests and 304 typed-edge requests (`tests/data/from_request.json`) |
| `exception`: every routing exception class with its PHP ancestry (`Error::is_a()`), MethodNotAllowedException's uppercased allowed methods and MissingMandatoryParametersException's route name, parameters and message (`Error::detail()`) | `Exception/*.php` (no upstream test class; used by the matcher and generator stages) |
| `url_generator::UrlGenerator`: `generate()` with localized routes (`_locale` from the parameters, the context or the default locale, `_canonical_route`, aliases), defaults and context parameters, optional and important variables, requirement checks anchored as a whole after removing look-arounds (GHSA-72xp-p242-47p9) in strict, logging (`Some(false)`) and unchecked (`None`) modes, path encoding with dot segments, host tokens, scheme requirements, the four reference types, extra and `_query` parameters compared with defaults by `==` and built with `http_build_query()` (RFC 3986), objects turned into their public properties or `__toString()` (circular references refused), fragments; `getRelativePath()`. The logger receives context values as strings; a subclass's `$decodedChars` is not ported | `Generator/UrlGenerator.php`, `UrlGeneratorInterface.php`, `ConfigurableRequirementsInterface.php`; UrlGeneratorTest 91 of 91; 3,000 `generate()` and 2,000 `getRelativePath()` calls recorded (`tests/data/url_generator.json`) |
| `compiled_url_generator::CompiledUrlGenerator` and `compiled_url_generator_dumper::CompiledUrlGeneratorDumper`: `getCompiledRoutes()` and `getCompiledAliases()` (alias chains with loosely compared cycle detection, missing targets, deprecations collected and triggered, `_canonical_route` for localized alias names) as data; `generate()` on that data (localized names by `_canonical_route`, alias deprecations). `dump()`, which writes the data as PHP code, is not ported (owner, November 24: a build-time emitter later); `compiled()` is what its file returns | `Generator/CompiledUrlGenerator.php`, `Generator/Dumper/CompiledUrlGeneratorDumper.php`, `GeneratorDumper.php`; CompiledUrlGeneratorDumperTest 21 of 21; 1,500 dumped collections and 3,690 calls through both generators recorded (`tests/data/compiled_url_generator.json`) |
| `url_matcher::UrlMatcher`: `match()` over the collection in priority order, the path decoded once (`rawurldecode()`, `''` read as `/`), static prefixes, path regexes made tolerant of a trailing slash, trailing variables, host regexes and their variables, schemes and methods (HEAD as GET), the collected methods (`MethodNotAllowedException`, first occurrences in order) and `NoConfigurationException` for `/` when nothing was collected; attributes as upstream builds them (defaults overridden by named matches, `_route` or the `_canonical_route` default, `_route_mapping`); routes compiled once, a route that does not compile failing the match that reaches it. A route condition throws upstream's `\LogicException` for a missing ExpressionLanguage component (ExpressionLanguage is not ported); `matchRequest()` matches the request's path info on a copy of the context filled by `fromRequest()`, so the matcher's context never changes | `Matcher/UrlMatcher.php`, `UrlMatcherInterface.php`, `RequestMatcherInterface.php`; UrlMatcherTest 85 of 91 (the 6 condition tests pending); 11,152 requests on 2,548 recorded collections (`tests/data/url_matcher.json`); `matchRequest()` on the 3,842 requests of `tests/data/from_request.json` |
| `redirectable_url_matcher::RedirectableUrlMatcher<R>`: for GET and HEAD, the slash-toggled path, then the collected schemes (first one), the slash-variant and fallback schemes, each retry a fresh match on a copy of the context; `redirect()` (`RedirectableUrlMatcherInterface`, implemented by `R`) gets the path still encoded, the `_route` as a `string` argument and the scheme, and its array is merged as `redirect() + $ret`; `redirect_in()` (by default `redirect()`) also gets the context PHP's `$this->context` is meanwhile, with the scheme changed on a scheme retry. Only routing exceptions are caught on a retry | `Matcher/RedirectableUrlMatcher.php`, `RedirectableUrlMatcherInterface.php`; RedirectableUrlMatcherTest 98 of 104 (its own 17 and the 81 inherited it does not override; the inherited condition tests pending); the same recorded requests, and `matchRequest()` on those of `tests/data/from_request.json`; `tests/redirect_in.rs` for the context |
| `static_prefix_collection::StaticPrefixCollection`: the prefix tree of routes in order, nested groups, common prefixes that stop at a sub-pattern of variable length (one that is not `([...]++)` and whose lookbehind PHP 8.4's PCRE2 10.44 refuses: not limited, or longer than 255 when it varies), UTF-8 characters kept whole; `populateCollection()` | `Matcher/Dumper/StaticPrefixCollection.php`; StaticPrefixCollectionTest 1 of 1 (its 7 cases) |
| `traceable_url_matcher::TraceableUrlMatcher`: `getTraces()` and `getTracesForRequest()`, the `UrlMatcher` loop recording why each route does or does not match (`ROUTE_DOES_NOT_MATCH`, `ROUTE_ALMOST_MATCHES`, `ROUTE_MATCHES`; for a path that does not match, the route without requirements, then the first requirement that fails); routing exceptions are caught. Route conditions as `UrlMatcher` (not evaluated) | `Matcher/TraceableUrlMatcher.php`; TraceableUrlMatcherTest 86 of 94 (`testMatchRouteOnMultipleHosts` and the 85 inherited; `test()`, `testRoutesWithConditions()` and the 6 inherited condition tests pending) |
| `compiled_url_matcher_dumper::CompiledUrlMatcherDumper` and `compiled_url_matcher::CompiledUrlMatcher`: `getCompiledRoutes()` as data ([`CompiledRoutes`], `to_array()` is upstream's array): hosts grouped by suffix, static routes (shadowed ones moved to the dynamic list), the regular expressions of the dynamic routes by modifiers and host, with the same marks and offsets, and the routes of each mark; `match()` on that data with upstream's trailing-slash, host, scheme and method rules, and the redirects of `RedirectableUrlMatcherInterface` (`CompiledUrlMatcher::redirectable`). Each expression is split into its alternatives (the translated regex engine has no branch-reset groups or `(*:mark)`), tried in order. Not ported: `dump()` (PHP code, owner, November 24), the retry with smaller chunks when PCRE finds an expression too large, route conditions (upstream's `\LogicException` for a missing ExpressionLanguage) | `Matcher/CompiledUrlMatcher.php`, `Matcher/Dumper/CompiledUrlMatcherDumper.php`, `CompiledUrlMatcherTrait.php`, `MatcherDumper.php`, `MatcherDumperInterface.php`; CompiledUrlMatcherTest 86 of 92 and CompiledRedirectableUrlMatcherTest 98 of 104 (the 6 condition tests of each pending); CompiledUrlMatcherDumperTest 1 of 3 (`testDump` and `testGenerateDumperMatcherWithObject` test `dump()`: n/a); the 15 `testDump` collections and 1,000 generated ones compiled and matched by PHP 8.4.27 (`tests/data/compiled_url_matcher.json`, `scripts/record.sh routing-compiled-url-matcher`): every compiled array equal but the 1,000-route one PCRE splits, and all 5,560 requests answered alike by both matchers |
| `router::Router` (feature `config`): options with upstream's defaults and messages, the route collection a config loader returns for the resource (a `RouteCollectionObject`, PHP's `\TypeError` for another value), the matcher and generator classes the options name (`register_matcher_class()`, `register_generator_class()`; compiled classes get the compiled routes), `setContext()` passed on, a subclass's `getRouteCollection()` override as `set_collection_loaded()` (run once on the loaded collection), `matchRequest()` through `RequestMatcherInterface` or `match()`, strict requirements, the default locale. With a `cache_dir` the compiled routes are built in memory: writing them as PHP files is not ported | `Router.php`, `RouterInterface.php`; RouterTest 13 of 13 |
| `dependency_injection::RoutingResolverPass` (feature `dependency-injection`): an `addLoader` call on `routing.resolver` per `routing.loader` service, by priority; nothing without the resolver | `DependencyInjection/RoutingResolverPass.php`; RoutingResolverPassTest 1 of 1 |
| `dependency_injection::AddExpressionLanguageProvidersPass` and `RoutingControllerPass` (feature `dependency-injection`): an `addExpressionLanguageProvider` call on `router.default` (or the `router` alias's target) per `routing.expression_language_provider` service; the `routing.controller`-tagged classes (the tag's `class` or the definition's class, by priority, each once) as the first argument of `routing.loader.attribute.services` | `DependencyInjection/AddExpressionLanguageProvidersPass.php`, `DependencyInjection/RoutingControllerPass.php`; AddExpressionLanguageProvidersPassTest 2 of 2, RoutingControllerPassTest 2 of 2 |
| `loader::{PhpFileLoader, YamlFileLoader, GlobFileLoader, DirectoryLoader, ObjectLoader, ContainerLoader, ClosureLoader}` (feature `config`, YAML with feature `yaml`): `supports()` by extension and type, upstream's key validation and messages for YAML routes, imports, aliases and `when@env` blocks, resources added per file, glob and directory imports, objects and services whose method returns the collection (PHP's `\TypeError`/`\LogicException` messages). Each PHP route file is a registered Rust port ([`PhpFile`](src/loader/php_file_loader.rs)): a closure called with a `RoutingConfigurator`, or a returned collection | `Loader/PhpFileLoader.php`, `Loader/YamlFileLoader.php`, `Loader/GlobFileLoader.php`, `Loader/DirectoryLoader.php`, `Loader/ObjectLoader.php`, `Loader/ContainerLoader.php`, `Loader/ClosureLoader.php`, `Loader/Configurator/Traits/HostTrait.php`, `Loader/Configurator/Traits/LocalizedRouteTrait.php`, `Loader/Configurator/Traits/PrefixTrait.php`; PhpFileLoaderTest 27, YamlFileLoaderTest 41, ObjectLoaderTest 5, DirectoryLoaderTest 3, GlobFileLoaderTest 2, ClosureLoaderTest 2, ContainerLoaderTest 1, PrefixTraitTest 1. Pending: YAML schema tests (need a JSON-schema validator) |
| `attribute::{Route, DeprecatedAlias}` and `loader::{AttributeClassLoader, AttributeFileLoader}` (feature `attribute`): the `#[Route]` attribute built from its arguments (named and positional, PHP's binding and type errors), routes of a class's and its methods' attributes (globals, localized paths and prefixes, env filtering, default route names, parameter defaults mapped into paths, aliases and deprecated aliases, upstream's messages), the class read from a symfony-dependency-injection `ClassRegistry` (PHP's reflection, recorded or declared); `findClass()` over the file's tokens (a `token_get_all()` subset, `src/php_tokens.rs`). Attribute subclasses with their own constructor are given one. No `ReflectionClassResource` is added | `Attribute/Route.php`, `Attribute/DeprecatedAlias.php`, `Loader/AttributeClassLoader.php`, `Loader/AttributeFileLoader.php`; RouteTest 1, AttributeClassLoaderTest 40, AttributeFileLoaderTest 14; tests/find_class_recorded.rs: `findClass()` gives PHP's answer on all 9,330 PHP files under `upstream/` |
| `loader::{AttributeDirectoryLoader, Psr4DirectoryLoader, AttributeServicesLoader}` (feature `attribute`): the classes of a directory's PHP files in sorted order (dot names skipped, links followed, abstract classes left out), a file located as a directory resource loaded as one file; a PSR-4 directory import (`namespace` and `_excluded`, upstream's message for an invalid prefix) whose classes come from the `ClassRegistry`, nested directories in the importing loader's directory; the `routing.controllers` import of the given classes | `Loader/AttributeDirectoryLoader.php`, `Loader/Psr4DirectoryLoader.php`, `Loader/AttributeServicesLoader.php`; AttributeDirectoryLoaderTest 5, Psr4DirectoryLoaderTest 8, AttributeServicesLoaderTest 2 |
| `loader::configurator::{RoutingConfigurator, CollectionConfigurator, ImportConfigurator, RouteConfigurator, AliasConfigurator}` and the `RouteTrait`/`AddTrait` traits: PHP's object handles are shared `RouteCollectionObject`s; `__destruct` is `Drop`, and an error raised there goes to an [`ErrorSlot`](src/loader/configurator/mod.rs) that the PHP-file loader returns after the call. The glob test checks that the glob resource is among the resources: the imported file's resource comes first here | `Loader/Configurator/*.php`, `Loader/Configurator/Traits/AddTrait.php`, `Loader/Configurator/Traits/RouteTrait.php` |
| `request_context_object::RequestContextObject`: a `RequestContext` as a shared PHP object (getters, fluent setters that return the object), the `router.request_context` service. `RoutingConfigurator` takes any file loader (`as_file_loader()`), as `MicroKernelTrait::loadRoutes()` gives the resolver's. It is a `UrlContextProvider` (the `url_helper` service's context); `exception::Class::from_name()` finds a routing exception class by the name a router object throws | none (PHP objects are their own handles) | framework-bundle tests/micro_kernel_trait.rs |
| `loader::configurator::routes_reference`: `RoutesReference`'s class name and the doc comments `PhpConfigReferenceDumpPass` writes into `config/reference.php` | `Loader/Configurator/RoutesReference.php` (no upstream test class; used by framework-bundle's PhpConfigReferenceDumpPassTest) |

`RouteCollection<T>` holds ordered `Definition<T>` registrations. Each
definition contains literal/parameter segments and a startup-created target
factory. A target implements `Target`, supplying canonical uppercase method
names, or `None` for any method. Factories receive named `Parameters` and
return the application's own typed route. There is no route-pattern parsing
or regex compilation at request time. The Axum server remains the HTTP
adapter. The crate itself has no demo, database, locale-enum or template types.

symfony-demo-rs's registrations live in `src/routing/collection.rs`; `src/routing.rs`
keeps its route enum, URL layouts and public matching facade. The independent
lab registers its own routes. Method refusals hold an ordered vector so
multiple registrations for one path can aggregate their Allow values.

`tests/upstream.rs` checks the typed subset against the assertions of 16
methods of `UrlMatcherTest.php` / `RedirectableUrlMatcherTest.php` at the
pinned (v8.1.11) commit `f3fefc6cad3748d538be970ca81b71f06d7aa8b3`, in
functions named `typed_*` after them. Rust calls use canonical method
tokens rather than PHP's lowercase constructor arguments; the expected
methods, route names, parameter values and redirect paths are preserved.
The upstream test classes themselves run on the ported matchers below.

An additional test compares 90 outcomes recorded directly from that installed
PHP matcher: `tests/data/matcher.json`. Regenerate from a symfony-demo-rs
checkout, with the original running, then copy the file here:

```sh
uv run python compare/routing_vectors.py
cargo test -p symfony-routing
```

The ported Route classes (`route`, `compiled_route`, `route_compiler`,
`request_context`, `route_collection`, `alias`, `url_generator`,
`compiled_url_generator`, `compiled_url_generator_dumper`, `url_matcher`,
`redirectable_url_matcher`) are Symfony's, and are not yet used by the
typed matcher and generator above. A collection owns its routes (PHP
shares Route objects between handles), and `compiler_class` is chosen at
build time with `Route::compile_with::<C>()`. Their tests are
`tests/route_test.rs`, `route_compiler_test.rs`, `compiled_route_test.rs`,
`route_collection_test.rs`, `request_context_test.rs`,
`url_generator_test.rs`, plus the replays `route_recorded.rs`
(`scripts/record.sh routing-route`), `request_context_recorded.rs`
(`scripts/record.sh routing-request-context`) and
`url_generator_recorded.rs` (`scripts/record.sh routing-url-generator`),
with `compiled_url_generator_dumper_test.rs` and
`compiled_url_generator_recorded.rs` (`scripts/record.sh
routing-compiled-url-generator`). Not reproduced, and refused instead:
the "called in" suffix of a TypeError for a non-string requirement, a
non-array `_route_mapping` default when a pattern adds a mapping, and a
`_canonical_route` default that cannot be concatenated in
`addNamePrefix()`.

Not implemented in the typed matcher and generator: arbitrary PCRE requirements, adjacent/greedy parameters,
optional-parameter/default inference, host or scheme routing, expression
conditions, route aliases, locale-aware generation, complete
named URL generation, relative URLs, or HttpKernel events. Application
factories explicitly provide defaults; URL layouts remain application-owned.
`PositiveInt64` deliberately describes the demo's fixed-width controller
argument, rather than claiming to implement an unbounded PHP regex integer.

All lookup is in memory and case-sensitive. No filesystem-dependent resource
lookup is introduced. Focused tests cover these contracts; there is no
extensive OS/filesystem test matrix.

`resources/schema/routing.schema.json` is upstream's
`Loader/schema/routing.schema.json`. The two `YamlFileLoaderTest::testSchema*`
tests check it with the opis/json-schema port
(php2rust/opis--json-schema-rs, a dev-dependency).
