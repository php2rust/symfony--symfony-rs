<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Security Bundle

Private workspace crate: a port of parts of `symfony/security-bundle`
(upstream commit of the pinned `upstream/symfony/security-bundle`). MIT;
Symfony source and tests copyright Fabien Potencier. No PHP source code is
used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Processor;
use php2rs_rustfony_security_bundle::dependency_injection::MainConfiguration;
use php2rs_rustfony_security_bundle::dependency_injection::security::user_provider::InMemoryFactory;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
# symfony_config::composer::set_installed_versions([("symfony/security-bundle", Some("8.2.3.0"))]);
let configuration = MainConfiguration::new(vec![], vec![Arc::new(InMemoryFactory::new())]);
let config = php_array![
    "providers" => php_array![
        "users" => php_array![
            "memory" => php_array![
                "users" => php_array!["kevin" => php_array!["password" => "pass", "roles" => "ROLE_USER"]],
            ],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["lazy" => true]],
];
let processed = Processor::new()
    .process_configuration(&configuration, &PhpArray::list([Value::Array(config)]))?;
let main = processed.get(&Key::from("firewalls")).and_then(Value::as_array)
    .and_then(|f| f.get(&Key::from("main"))).and_then(Value::as_array).cloned().unwrap_or_default();
assert_eq!(main.get(&Key::from("user_checker")), Some(&Value::from("security.user_checker")));
# Ok(())
# }
```

| Contract | Source | Evidence |
|---|---|---|
| The `security` configuration tree: access denied URL, session fixation strategy, `expose_security_errors` (strings become `ExposeSecurityLevel` cases), deprecated `erase_credentials`, access decision manager, password hashers, user providers (`id`, `chain` and the factories' keys), firewalls (logout with CSRF defaults, cookies and `Clear-Site-Data` directives, switch user, required badges, the factories' keys, unreachable `check_path`s), access control, role hierarchy | `DependencyInjection/MainConfiguration.php` | MainConfigurationTest (15) |
| `AuthenticatorFactoryInterface` (with `AbstractFactory`, `StatelessAuthenticatorFactoryInterface`, `FirewallListenerFactoryInterface` and `PrependExtensionInterface` as methods with defaults), `UserProviderFactoryInterface`, `InMemoryFactory` (the `memory` provider: its configuration and the `security.user.provider.in_memory` child definition with the users) | `DependencyInjection/Security/Factory/AuthenticatorFactoryInterface.php`, `DependencyInjection/Security/UserProvider/*.php` | MainConfigurationTest, `in_memory_factory_test.rs` |
| `SecurityExtension`: `load()` (the service files, password hashers with the `auto`/`bcrypt`/`argon2i`/`argon2id`/`native`/`sodium`/`plaintext`/`pbkdf2` algorithms and migrations, user providers, firewalls with their contexts, context listeners, logout, switch user, user checkers, event dispatchers and the lazy firewall listeners, access control request matchers, role hierarchy, access decision strategies), `prepend()`, `getConfiguration()` | `DependencyInjection/SecurityExtension.php` | `extension_recorded.rs`: the `YamlReferenceDumper` reference, 7 `processConfiguration()` calls and 15 `load()`s recorded from PHP (`scripts/record.sh security-bundle-extension`) |
| The service files the extension loads | `Resources/config/*.php` | `extension_recorded.rs` |
| Authenticator factories: `form_login` and `http_basic` (with `AbstractFactory`'s success and failure handlers), `remember_me` (signature, persistent with a token provider and verifier, or a custom handler; the cookie's `secure` and `samesite` defaults from `framework.session` in `prepend()`), `login_throttling` (the local and global fixed-window limiters, their storage and the `lock.factory` reference) `login_link` (signature hasher, expired-link storage, handler and authenticator) and `access_token` (token extractors, a chain of them, and one token handler: a service `id`, `oidc_user_info` with its HTTP client and discovery, `oidc` with its signature and JWKSet or discovery clients, JWE support and the `security:oidc:generate-token` generators, `cas`, `oauth2`). The remember-me and login link factories load their service files. `willBeAvailable()` and `class_exists()` look the classes up in the container's class registry | `DependencyInjection/Security/Factory/{AbstractFactory,FormLoginFactory,HttpBasicFactory,RememberMeFactory,LoginThrottlingFactory,LoginLinkFactory,AccessTokenFactory}.php`, `DependencyInjection/Security/AccessToken/*.php`, `Resources/config/security_authenticator_{remember_me,login_link}.php` | AbstractFactoryTest, RememberMeFactoryTest (6), LoginThrottlingFactoryTest (4), LoginLinkFactoryTest (1), AccessTokenFactoryTest |
| `SecurityBundle` (the compiler passes; `add_factories()` gives the extension the authenticator and user provider factories) | `SecurityBundle.php` | `extension_recorded.rs` |
| The `json_login` (an `AbstractFactory` with no default handler options), `x509` and `remote_user` authenticator factories | `DependencyInjection/Security/Factory/{JsonLoginFactory,X509Factory,RemoteUserFactory}.php` | Yaml/PhpCompleteConfigurationTest (62): the PHP fixtures are the configs PHP recorded they give the extension (`tests/data/passes.json`) |
| The `custom_authenticators` factory (the authenticator service ids; its `configure_firewall()` adds the singular `custom_authenticator` key for XML and removes an empty list, which upstream does on the firewall node with `$builder->end()->end()`) and the `ldap` user provider factory (the `security.user.provider.ldap` child definition); the `form_login_ldap`, `json_login_ldap` and `http_basic_ldap` factories (`LdapFactoryTrait`: the parent's authenticator moved to `<id>.inner` and decorated by an `LdapAuthenticator`, a `CheckLdapCredentialsListener` per firewall) | `DependencyInjection/Security/Factory/CustomAuthenticatorFactory.php`, `DependencyInjection/Security/UserProvider/LdapFactory.php`, `DependencyInjection/Security/Factory/{LdapFactoryTrait,FormLoginLdapFactory,JsonLoginLdapFactory,HttpBasicLdapFactory}.php` | SecurityExtensionTest (59) |
| `FirewallMap` (the `_firewall_context` attribute, contexts from the container), `FirewallContext`, `LazyFirewallContext` (listeners that only tell lazily run in the token storage's initializer through `LazyResponseEvent`), `FirewallConfig`, and the `FirewallListener` (the logout URL generator's current firewall) | `Security/FirewallMap.php`, `Security/FirewallContext.php`, `Security/LazyFirewallContext.php`, `Security/FirewallConfig.php`, `EventListener/FirewallListener.php` | FirewallMapTest (3), FirewallContextTest (1), FirewallConfigTest (1), LazyFirewallContextTest (1) |
| Debug: `TraceableFirewallListener` (wraps each listener, also those of a lazy context, in a `WrappedLazyListener` that keeps its response, time and class; `getAuthenticatorsInfo()` from the first `TraceableAuthenticatorManagerListener`), `VoteListener` (votes to the `TraceableAccessDecisionManager`) | `Debug/TraceableFirewallListener.php`, `Debug/WrappedLazyListener.php`, `EventListener/VoteListener.php` | TraceableFirewallListenerTest (5), VoteListenerTest (1) |
| Run-time constructors (`services::register_classes()`, given by `SecurityBundle::build()` through `run_time_classes()`) of the services a request uses: token storages, trust resolver, the in-memory and chain (`LazyChainUserProvider`) user providers, voters (also traceable), strategies, access decision managers (voters iterated at each decision), authorization checker, access map, channel, context (user providers iterated at each use), access and exception listeners, authenticator manager and its (traceable) listener, `HttpUtils` over the router, logout URL generator, value resolvers, `IsGrantedAttributeListener`, firewall configs, contexts (listeners iterated at each use) and map, (traceable) firewall listener, `VoteListener`, the closure voter; the bridges (`services::bridge`): password hasher factory and `UserPasswordHasher`, the form `PasswordHasherListener` and its type extensions, `ImpersonateUrlGenerator` (ImpersonateUrlGeneratorTest 3), Twig's `SecurityExtension` and `LogoutUrlExtension`; the logout services (`services::logout`: the firewall's `LogoutListener` and the default, session, cookie clearing, `Clear-Site-Data` and CSRF token clearing `LogoutEvent` listeners), the remember-me services (`services::remember_me`: response listener, signature hasher (with the expired signatures storage of `max_uses`), signature and persistent handlers, the cache token verifier, the firewall-aware handler, the conditions and remember-me listeners, the authenticator) and the authenticator manager's event listeners (`services::authentication_listeners`: user provider, credentials, password migration, user checker, session strategy and CSRF protection listeners, the in-memory and chain user checkers, the session authentication strategy), the JSON login, X.509 and remote user authenticators and the custom success and failure handlers, and the login link services (`services::login_link`: expired link storage over a cache pool, `LoginLinkHandler` over the router, the firewall-aware handler and the authenticator). `SecurityBundle::new()` embeds the presence of its `Resources/views` (`php2rs-rustfony-web-profiler-bundle` has the profiler template). Not supported: firewall request matchers, entry points other than authenticators and `EntryPointObject`s, and access denied handlers | none | symfony-framework-bundle tests/security_recorded.rs (a recorded kernel with `SecurityBundle`) |
| Run-time constructors of the access token services (`services::access_token`): the header, query string, form-encoded body and chain extractors, `AccessTokenAuthenticator`, (feature `http-client`) the CAS 2.0 token handler and (feature `oidc`, `services::oidc`) the OIDC token handler with its algorithms, key sets and JWE support. A token handler or extractor service is a `ServiceObject` over the trait (`handler_value()`, `extractor_value()`) | `Resources/config/security_authenticator_access_token.php`, `DependencyInjection/Security/AccessToken/CasTokenHandlerFactory.php` | AccessTokenTest |
| The `Security` helper (`security.helper`): the user and token, `isGranted()`/`isGrantedForUser()` and their access decisions, the request's firewall config, `login()` (the firewall's single authenticator other than remember-me, or one by name or service id; the user checker's `checkPreAuth()`; the manager's `authenticateUser()`; the token stored in another firewall's session key) and `logout()` (the `logout` CSRF check, the firewall's `LogoutEvent`, the token removed). Its services are read from the container's PHP values | `Security.php` | SecurityTest (16) |
| `SecurityDataCollector` (the profiler's `security` data: token, user, roles and inherited roles, impersonation and its exit path, logout URL, the voters, strategy and decision log of a `TraceableAccessDecisionManager`, the request's firewall config, the debug firewall's listeners and authenticators info, the profile token cookies of a stateful firewall; `lateCollect()` clones the data). The listeners and authenticators info stay Rust values; an exception of the token storage or firewall map leaves the profiler's collection (`try_collect_handle()`) as in PHP, and reads as none in `collect()` | `DataCollector/SecurityDataCollector.php` | SecurityDataCollectorTest (12) |
| Commands (feature `console`): `debug:firewall` (the firewall list; for one firewall its config, user switching, event listeners of its dispatcher with `--events`, authenticators, unwrapping traceable ones), `debug:roles` (the role hierarchy as text or as a Mermaid flowchart, with the `DebugRoleHierarchy` of `RegisterDebugRoleHierarchyPass`) and the deprecated `debug:security:role-hierarchy` (the Mermaid flowchart, `--direction`). Contexts and dispatchers are read from the containers' PHP values | `Command/DebugFirewallCommand.php`, `Command/DebugRolesCommand.php`, `Debug/DebugRoleHierarchy.php`, `Command/SecurityRoleHierarchyDumpCommand.php` | DebugFirewallCommandTest (5), SecurityRoleHierarchyDumpCommandTest (3) |
| `ExpressionCacheWarmer` (each security expression parsed with the `ExpressionVoter`'s variable names, so the voter reads the warmed cache entries) | `CacheWarmer/ExpressionCacheWarmer.php` | ExpressionCacheWarmerTest (2) |
| `FirewallAwareTrait` (the service of the current request's firewall from a locator by firewall name, with upstream's `LogicException`s), `UserAuthenticator` and `FirewallAwareLoginLinkHandler` over it | `Security/FirewallAwareTrait.php`, `Security/UserAuthenticator.php`, `LoginLink/FirewallAwareLoginLinkHandler.php` | UserAuthenticatorTest (1), FirewallAwareLoginLinkHandlerTest (1) |
| The `oidc_login` authenticator: `OidcLoginFactory` (configuration, the start, callback and logout routes, the back-channel logout), the `oidc` user provider factory, the controllers and `OidcLoginRouteLoader`; the run-time constructors are `services::oidc_login` (feature `oidc`) | `DependencyInjection/Security/Factory/OidcLoginFactory.php`, `DependencyInjection/Security/UserProvider/OidcFactory.php`, `Controller/OidcLogin*.php`, `Routing/OidcLoginRouteLoader.php` | OidcLoginRouteLoaderTest (13), OidcBackChannelLogoutTest (4) |
| The `resource_metadata` option of `access_token` (RFC 9728): `ProtectedResourceMetadataController` and its route loader; `SecurityRouteLoader` (`security.route_loader`: the routes of all firewalls) | `Controller/ProtectedResourceMetadataController.php`, `Routing/ProtectedResourceMetadataRouteLoader.php`, `Routing/SecurityRouteLoader.php` | the tests of the same names |
| `LogoutRouteLoader` (a `_logout_<firewall>` route per logout path, aliases for firewalls that share one, the `ContainerParametersResource` of the parameter) | `Routing/LogoutRouteLoader.php` | LogoutRouteLoaderTest (1) |
| The functional tests' application: upstream's `Tests/Functional/app` `AppKernel` (`tests/functional/app.rs`) on the classes PHP declared for each test class (`tests/data/functional/*.json`, `scripts/record.sh security-bundle-functional-kernel`), its test bundles (`tests/functional/bundles.rs`), the `data_collector.security` service and an application's own entry point service (`EntryPointObject`). Browser scenarios (`tests/functional/scenario.rs`: requests, cookies of the jar, CSRF token storage calls in a request's context, login links, several root configs, `loginUser()`, the `Security` helper) are compared with the responses and cookies PHP gave for the same steps | `Tests/Functional/app/AppKernel.php`, `Tests/Functional/AbstractWebTestCase.php` | MissingUserProviderTest (1), AutowiringTypesTest (1), EventAliasTest (1), FirewallEntryPointTest (1), LogoutTest (4), PreAuthenticatedTest (1), RememberMeCookieTest (2), JsonLoginTest (4), LoginLinkAuthenticationTest (3), RememberMeTest (10; test bundle `tests/functional/remember_me_bundle.rs`), AuthenticatorTest (6; test bundle `tests/functional/authenticator_bundle.rs`: its `dummy_form_login` factory, custom authenticators and `AbstractController` controller services), JsonLoginLdapTest (2; `tests/functional/json_login_ldap_bundle.rs`: `JsonLdapLoginBundle`'s `TestController` and `DummyRoleFetcher`, the test's stub LDAP adapter), SecurityTest (13; `tests/functional/security_test_bundle.rs`: `SecuredPageBundle`'s `ArrayUserProvider` and `AdminController`, `UserWithoutEquatable` and the controllers that call the `Security` helper's `login()` and `logout()`; scenario steps `loginUser()`, service properties, the helper's user and checks), FormLoginTest (9), AuthenticationCommencingTest (1) and SecurityRoutingIntegrationTest (9; `tests/functional/form_login_bundle.rs`: `FormLoginBundle`'s controllers, its Twig templates compiled by `build.rs` from `tests/fixtures/form_login`, the request tracker; scenario steps form submits, redirects, page texts, links, server parameters, several clients), LocalizedRoutesAsPathTest (4; with `LocalizedFormFailureHandler` and the form login's `use_forward`) SwitchUserTest (4; the `SwitchUserListener` service constructor; scenario steps followed redirects, the profile's security collector user, requests with a body) and CsrfFormLoginTest (4; `tests/functional/csrf_form_login_bundle.rs`: `CsrfFormLoginBundle`'s `LoginController` and `UserLoginType`, its views compiled by `build.rs` from `tests/fixtures/csrf_form_login` with twig-bridge's `FormExtension`; scenario step link clicks; the CSRF tokens masked), each also compared with PHP's recorded result (FormLoginTest's login throttling: the minutes to wait, which depend on the clock, masked) |
| The compiler passes: `AddExpressionLanguageProvidersPass`, `AddSecurityVotersPass`, `AddSessionDomainConstraintPass`, `MakeFirewallsEventDispatcherTraceablePass`, `RegisterCsrfFeaturesPass`, `RegisterDebugRoleHierarchyPass`, `RegisterEntryPointPass`, `RegisterGlobalSecurityEventListenersPass`, `RegisterLdapLocatorPass`, `RegisterTokenUsageTrackingPass`, `RemoveSecurityDataCollectorListenerPass`, `RemoveUnusedChannelListenerPass`, `ReplaceDecoratedRememberMeHandlerPass`, `SortFirewallListenersPass` | `DependencyInjection/Compiler/*.php` | AddExpressionLanguageProvidersPassTest (2), AddSecurityVotersPassTest (7), AddSessionDomainConstraintPassTest (7; its containers load FrameworkExtension and get `security.http_utils` with the classes, packages and redirects PHP recorded: `tests/data/session_domain.json`, `scripts/record.sh security-bundle-session-domain`), MakeFirewallsEventDispatcherTraceablePassTest (2), RegisterEntryPointsPassTest (1), RegisterGlobalSecurityEventListenersPassTest (5), RegisterTokenUsageTrackingPassTest (3), SortFirewallListenersPassTest (1). The tests that compile a container with the extension use the classes PHP declares for them (`tests/data/passes.json`, `scripts/record.sh security-bundle-passes`) |
| `DecoratedRememberMeHandler`: forwards `createRememberMeCookie()`, `consumeRememberMeCookie()` and `clearRememberMeCookie()` to the handler it decorates; its run-time constructor (`services::remember_me`) | `RememberMe/DecoratedRememberMeHandler.php` | decorated_remember_me_handler_test (1; no upstream test) |
| An application's own voters and users as PHP objects, and `AuthorizationChecker`, `Security`, `FirewallMap` and `FirewallConfig` called by name (`services/by_name.rs`) | `Security.php`, `Security/FirewallMap.php`, `Security/FirewallConfig.php` | recorded `objects-by-name` (15 cases) |

Differences from PHP:

- `required_badges` knows the badge classes of symfony/security-http only:
  PHP's `class_exists()` also accepts any other loaded class.
- `ldap_users_only`: upstream's check that the installed symfony/ldap has
  the option (`property_exists()`) is left out.
- `debug:roles` knows from the type of its role hierarchy, not from its
  class, if it is the component's one.
- The voters and the decision log of `SecurityDataCollector` have their
  final form before `lateCollect()`.
- An error of a lazy success or failure handler shows when the handler is
  used, not when its options are set.
- `security:oidc:generate-token` is not a service of the container.
- `class_exists()`, `is_a()` and `method_exists()` look the class up in the
  container's class registry; `SortFirewallListenersPass` takes a
  listener's `getPriority()` from the registry (its implementation or its
  recorded return value).
- `SecurityBundle` adds the `form_login`, `form_login_ldap`,
  `json_login`, `json_login_ldap`, `http_basic`, `http_basic_ldap`,
  `remember_me`, `x509`, `remote_user`, `custom_authenticators`,
  `login_throttling`, `login_link` and `access_token` factories and the
  `memory` and `ldap` user provider factories. An LDAP authenticator
  factory (`LdapFactoryTrait`) is `LdapVariant<F>` over its parent
  factory; `HttpBasicLdapFactory::create()` (the authentication provider
  services Symfony 6 removed, called by nothing) is not ported. The LDAP
  services' run-time constructors (`Ldap`, the ext-ldap `Adapter`,
  `LdapUserProvider`, `LdapAuthenticator`, `CheckLdapCredentialsListener`
  over `security.ldap_locator`) are `services::ldap`, behind feature
  `ldap` (symfony-ldap).
- `LoginThrottlingFactory` takes the Rate Limiter and Lock components as
  installed: its `class_exists()` checks are always true.
- Login throttling at run time (`services::login_throttling`):
  `DefaultLoginRateLimiter` and `LoginThrottlingListener`; the limiters'
  `RateLimiterFactory` does not use its lock factory (see
  FrameworkBundle's `rate_limiter_services`). A login failure's exception
  is stored in the session: the bundle lets the session storage
  unserialize the security classes, as PHP's autoloader finds them.

The `oidc` token handler's run-time constructors (feature `oidc`) are
`services::oidc`: the algorithm services, `AlgorithmManagerFactory` and
its `create()`, `JWKSet::createFromJson()`, and `OidcTokenHandler` with
its `enableJweSupport()` and `enableDiscovery()` calls. The
`RSA-OAEP` algorithm service exists but its keys never decrypt
(crates/security-http/README.md). AccessTokenTest's three OIDC tests
are not compared with PHP's recording (their tokens depend on the time
and web-token/jwt-library is not in the oracle's installation); they
check upstream's assertions.
