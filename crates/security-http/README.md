# Symfony Security HTTP

Private workspace crate: a port of parts of `symfony/security-http`
(upstream commit of the pinned `upstream/symfony/security-http`). MIT;
Symfony source and tests copyright Fabien Potencier. No PHP source code is
used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php_value::Value;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::InMemoryUser;
use symfony_security_http::attribute::CurrentUser;
use symfony_security_http::controller::UserValueResolver;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
# let request = php_value::Handle::new(symfony_http_foundation::request::Request::create("/")?);
let user = InMemoryUser::new(Some("kevin"), Some("pass"), vec!["ROLE_USER".into()], true)?.into_ref();
let storage = Arc::new(TokenStorage::new());
storage.set_token(Some(UsernamePasswordToken::new(user, "main", vec![])?.into_ref()))?;

// fn action(#[CurrentUser] InMemoryUser $user)
let argument = ArgumentMetadata::new(
    "user",
    Some("Symfony\\Component\\Security\\Core\\User\\InMemoryUser"),
    false, false, Value::Null, false,
    vec![CurrentUser::new().object()],
    "n/a",
);
let resolved = UserValueResolver::new(storage).resolve(&request, &argument)?;
assert_eq!(resolved.len(), 1);
# Ok(())
# }
```

| Contract | Source | Evidence |
|---|---|---|
| `#[IsGranted]` as an attribute object (string attribute; subject a controller argument's name, an array of them, or `null`; message, status code, exception code; methods upper-cased, `HEAD` with `GET`) | `Attribute/IsGranted.php` | IsGrantedAttributeListenerTest |
| `IsGrantedAttributeListener`: the `kernel.controller_arguments.IsGranted` attribute event and the internal `onKernelControllerArguments()` (`IsGranted` attributes and subclasses by `instanceof`), subjects from the named arguments (`RuntimeException` for a missing one), from an `Expression` (with an expression language: `args`, `request`, `this`) or a closure (`$args`, `$request`, `$this`), `AccessDeniedException` with attributes, subject and access decision, or `HttpException` with the attribute's status code | `EventListener/IsGrantedAttributeListener.php` | IsGrantedAttributeListenerTest (27), IsGrantedAttributeWithClosureListenerTest (13 of 14) |
| `Firewall` (`kernel.request` at priority 8 runs the matched firewall's listeners by priority, the logout listener last, stops at a response; `kernel.finish_request` unregisters the exception listener) and `FirewallMap` (request matchers, listeners, exception and logout listeners) | `Firewall.php`, `FirewallMap.php`, `FirewallMapInterface.php`, `Firewall/FirewallListenerInterface.php` | FirewallTest (4), FirewallMapTest (3) |
| `ContextListener`: reads the token from the session (`_security_<context>`, `unserialize()` with allowed classes, invalid values logged without the session content), refreshes the user with the user providers (unsupported users, not found users, changed users and impersonators, hashed passwords with crc32c), `TokenDeauthenticatedEvent`, and on `kernel.response` writes or removes the token, with the session usage tracker kept off for its own reads and writes | `Firewall/ContextListener.php`, `Event/TokenDeauthenticatedEvent.php` | ContextListenerTest (26 of 33) |
| `AccessMap` (request matchers to attributes and a channel, the first match wins) | `AccessMap.php`, `AccessMapInterface.php` | AccessMapTest (2) |
| `ChannelListener`: a 301 redirect to the access map's channel (`http`/`https`, custom ports, query string kept; log lines for forwarded HTTPS headers) | `Firewall/ChannelListener.php` | ChannelListenerTest (5) |
| `AccessListener`: the access map's attributes in `_access_control_attributes`, lazy for `PUBLIC_ACCESS`, `decide()` with several attributes allowed and a `NullToken` without a token, `AccessDeniedException` with attributes, subject and access decision; refuses `$exceptionOnNoToken` | `Firewall/AccessListener.php` | AccessListenerTest (9) |
| `LazyResponseEvent` (listeners run on a copy of the event; a response is thrown in a `LazyResponseException`) | `Event/LazyResponseEvent.php` | AccessListenerTest |
| `AuthenticatorManager`: `supports()` (lazy, supported, skipped, `_security_authenticators` and `_security_skipped_authenticators` attributes), `authenticateRequest()` and `authenticateUser()`: `CheckPassportEvent`, unresolved and required badges, `AuthenticationTokenCreatedEvent`, `security.authentication.success`, the token in storage, `security.interactive_login`, `LoginSuccessEvent`; failures to `LoginFailureEvent` with sensitive exceptions hidden behind `BadCredentialsException` by `ExposeSecurityLevel`; the legacy `$eraseCredentials` argument deprecated; and `AuthenticatorManagerListener` | `Authentication/AuthenticatorManager.php`, `Authentication/AuthenticatorManagerInterface.php`, `Authentication/UserAuthenticatorInterface.php`, `Firewall/AuthenticatorManagerListener.php`, `Event/{CheckPassport,AuthenticationTokenCreated,InteractiveLogin,LoginSuccess,LoginFailure}Event.php`, `SecurityEvents.php`, `Authenticator/Token/PostAuthenticationToken.php` | AuthenticatorManagerTest (18) |
| Login listeners: `CheckCredentialsListener` (password credentials with the hasher factory, custom credentials), `UserCheckerListener` (pre and post auth, `PreAuthenticatedUserBadge`), `UserProviderListener`, `PasswordMigratingListener` (rehash with the badge's upgrader or the user loader's provider), `SessionStrategyListener`, `CsrfProtectionListener`, and `SessionAuthenticationStrategy` (none, migrate, invalidate; the CSRF storage cleared on migration) | `EventListener/{CheckCredentials,UserChecker,UserProvider,PasswordMigrating,SessionStrategy,CsrfProtection}Listener.php`, `Session/SessionAuthenticationStrategy*.php`, `Authenticator/Passport/Credentials/CustomCredentials.php`, `Authenticator/Passport/Badge/PreAuthenticatedUserBadge.php` | 30 tests of the listener tests and SessionAuthenticationStrategyTest |
| Logout: `LogoutListener` (logout path, CSRF token from the request parameters, `LogoutEvent`, a `RuntimeException` without a response; priority -127) and the `LogoutEvent` listeners `SessionLogoutListener`, `CsrfTokenClearingLogoutListener` (a session storage is kept on a request without a previous session), `CookieClearingLogoutListener`, `ClearSiteDataLogoutListener` and `DefaultLogoutListener` | `Firewall/LogoutListener.php`, `Event/LogoutEvent.php`, `EventListener/{Session,CsrfTokenClearing,CookieClearing,ClearSiteData,Default}LogoutListener.php` | LogoutListenerTest (6) and the logout listener tests (5) |
| `HttpUtils`: redirect responses (paths, absolute URLs, route names; foreign hosts refused by the domain patterns), sub-requests (cookies, server, session, security attributes, `_format`, locale; trusted proxy prefixes dropped from the generator's base URL), `checkRequestPath()` (paths, route names and aliases through the URL generator and matcher), `generateUri()` (scalar and stringable attributes as route parameters, no query string, fragment kept) | `HttpUtils.php`, `SecurityRequestAttributes.php` | HttpUtilsTest (33) |
| `ExceptionListener`: the first security exception of the thrown chain; authentication exceptions to the entry point (or a 401 `HttpException`), access denied to an `AccessDeniedHttpException` with the entry point for a user not fully authenticated, the access denied handler or the error page sub-request; lazy responses; logout exceptions; the target path in the session; `register()`/`unregister()` on `kernel.exception` | `Firewall/ExceptionListener.php`, `EntryPoint/AuthenticationEntryPointInterface.php`, `EntryPoint/Exception/NotAnEntryPointException.php`, `Authorization/AccessDeniedHandlerInterface.php`, `Util/TargetPathTrait.php` | ExceptionListenerTest (8) |
| `LogoutUrlGenerator` (registered listeners; the firewall from the key, the token, the current firewall or its context; paths, URLs and routes, CSRF token parameter) | `Logout/LogoutUrlGenerator.php` | LogoutUrlGeneratorTest (9) |
| `TraceableAuthenticatorManagerListener`: collects the skipped and supported authenticators of each request (unwrapped: `TraceableAuthenticator` is not ported); `FirewallListenerInterface::class()` and downcasts for `instanceof`; `Firewall::on_kernel_request_with()` for a subclass's `callListeners()` | `Authenticator/Debug/TraceableAuthenticatorManagerListener.php`, `Firewall.php` | security-bundle TraceableFirewallListenerTest |
| `ExposeSecurityLevel` (the cases as PHP enum objects, one per case, for the bundle's configuration) | `Authentication/ExposeSecurityLevel.php` | security-bundle MainConfigurationTest |
| `#[CurrentUser]` (a `ValueResolver` attribute) and `UserValueResolver`: the token's user for a `UserInterface` argument or one with the attribute, the default value or `null` without a user, `AccessDeniedException` for no user or a user of another type (union types too) | `Attribute/CurrentUser.php`, `Controller/UserValueResolver.php` | UserValueResolverTest (13) |
| `SecurityTokenValueResolver`: the token storage's token for an argument typed `TokenInterface` or a token class (security-core's, and those declared with `register_token_type()`), nothing for a nullable argument without a token, a 401 `HttpException` otherwise | `Controller/SecurityTokenValueResolver.php` | SecurityTokenValueResolverTest (7) |
| `IsGrantedContext` (token, user, `isGranted()`, `isAuthenticated()`, `isAuthenticatedFully()`, `isImpersonator()`; a PHP object, the `ClosureVoter`'s context), `ImpersonateUrlGenerator` (impersonation and exit paths and URLs from the current firewall's `switch_user` config, `SwitchUserConfigs`; the exit path keeps the request's path and query) | `Attribute/IsGrantedContext.php`, `Impersonate/ImpersonateUrlGenerator.php` | ClosureVoterTest (security-core); twig-bridge SecurityExtensionTest |
| Remember-me: `RememberMeDetails`, `SignatureRememberMeHandler` (signed cookies with security-core's `SignatureHasher`), `PersistentRememberMeHandler` (token provider, optional token verifier, cookie theft, series rotation), `ResponseListener` (the cookie of the request attribute), `RememberMeAuthenticator`, `CheckRememberMeConditionsListener` and `RememberMeListener` (cookie cleared on login failure, logout and token deauthentication); http-foundation `CookieObject` for a cookie as a PHP value | `RememberMe/*.php`, `Authenticator/RememberMeAuthenticator.php`, `EventListener/{CheckRememberMeConditions,RememberMe}Listener.php` | RememberMeDetailsTest, ResponseListenerTest, SignatureRememberMeHandlerTest, PersistentRememberMeHandlerTest, RememberMeAuthenticatorTest, CheckRememberMeConditionsListenerTest, RememberMeListenerTest (59) |
| Pre-authenticated users: `X509Authenticator` (user key, or the e-mail or custom field of the certificate DN; spoofed DN fields refused) and `RemoteUserAuthenticator` on the shared `AbstractPreAuthenticatedAuthenticator` (existing tokens of the same user kept, token cleared on failure); `AuthenticationUtils` (last error and username from the request or the session) | `Authenticator/{AbstractPreAuthenticated,X509,RemoteUser}Authenticator.php`, `Authentication/AuthenticationUtils.php` | X509AuthenticatorTest, RemoteUserAuthenticatorTest, AuthenticationUtilsTest, TargetPathTraitTest (21) |
| `JsonLoginAuthenticator` (JSON request or content type, check path, property paths for the username and password, `BadRequestHttpException` with the `json` request format, translated or `strtr()` failure messages), `AbstractAuthenticator::createToken()` | `Authenticator/JsonLoginAuthenticator.php`, `Authenticator/AbstractAuthenticator.php` | JsonLoginAuthenticatorTest, AbstractAuthenticatorTest, AbstractLoginFormAuthenticatorTest (10) |
| Access tokens: `AccessTokenAuthenticator` (`WWW-Authenticate` failure header, user provider for badges without a loader or with a `FallbackUserLoader`), header, query, form-encoded body and chain extractors | `Authenticator/AccessTokenAuthenticator.php`, `Authenticator/FallbackUserLoader.php`, `AccessToken/*.php` (not `Cas`, `OAuth2`, `Oidc`) | AccessTokenAuthenticatorTest and the `AccessToken` authenticator tests (25) |
| `#[IsCsrfTokenValid]` and `IsCsrfTokenValidAttributeListener`: the token id (a string or an `Expression`), the token key, the methods and the token source (payload, query, header); `InvalidCsrfTokenException` for an invalid token | `Attribute/IsCsrfTokenValid.php`, `EventListener/IsCsrfTokenValidAttributeListener.php` | IsCsrfTokenValidAttributeListenerTest (20) |
| Login throttling: `DefaultLoginRateLimiter` (a global limit by IP and a local limit by username+IP, keys `hash_hmac('sha256')` with the secret; a successful login resets the local limit only) and `LoginThrottlingListener` (peek before the login, consume on a failure, `TooManyLoginAttemptsAuthenticationException` with the minutes to wait) over http-foundation's request rate limiters | `RateLimiter/DefaultLoginRateLimiter.php`, `EventListener/LoginThrottlingListener.php` | LoginThrottlingListenerTest (6) |
| `SwitchUserListener` (the username from the query, the body or a header; switch and exit, `SwitchUserToken` with the originating URI, `security.switch_user` events whose listeners can replace the token, the original user refreshed on exit, a 403 for any authentication failure, a redirect to the URI or a target route unless stateless) and `SwitchUserEvent` | `Firewall/SwitchUserListener.php`, `Event/SwitchUserEvent.php` | SwitchUserListenerTest (17) |
| Login links: `LoginLinkHandler` (signed URLs with security-core's `SignatureHasher`, the `user` and `expires` query parameters, a route or the request's base URL, expired and invalid link exceptions), `LoginLinkDetails`, `LoginLinkAuthenticator` (check route, `check_post_only`, `InvalidLoginLinkAuthenticationException`) | `LoginLink/*.php`, `Authenticator/LoginLinkAuthenticator.php` | LoginLinkHandlerTest (14), LoginLinkAuthenticatorTest (5) |
| CAS and OAuth2 token handlers (feature `http-client`): `Cas2Handler` (the service URL of the current request, trusted hosts required, the `serviceValidate` answer read with the namespace prefix as `SimpleXMLElement` does, no redirects) and `Oauth2TokenHandler` (RFC 7662 introspection, `active` must be `true`, every failure a `BadCredentialsException`, an `OAuth2User` of the camel-cased claims with only recognizable booleans for the verified claims). The client is given: PHP's `HttpClient::create()` default is not ported | `AccessToken/Cas/Cas2Handler.php`, `AccessToken/OAuth2/Oauth2TokenHandler.php` | Cas2HandlerTest (9), OAuth2TokenHandlerTest (5) |

Not ported: the rest of the component (the OIDC token handlers, `oidc:token:generate`, ...). The expression
cases of `testAccessDeniedMessages` and the closure one stay out: their
messages name the closure from PHP reflection. Pending ContextListenerTest tests need token classes of the
test (`NullUserToken`, `CustomToken`); five are `n/a` (Rust types refuse
a provider or a dispatcher of the wrong type; PHP lazy objects).

The kernel sees a security-core exception (`AccessDeniedException`, ...)
as a plain `\Exception` (http-kernel has no hook for its class chain);
the firewall's `ExceptionListener` turns it into an HTTP exception.
