<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Security Core

Private workspace crate: a port of `symfony/security-core` v8.2.3
(`38c10748`). MIT; Symfony source and tests copyright Fabien
Potencier. No PHP source code is used. Unofficial, not affiliated with or
endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_core::authentication::token::UsernamePasswordToken;
use php2rs_rustfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use php2rs_rustfony_security_core::authorization::voter::RoleVoter;
use php2rs_rustfony_security_core::authorization::{
    AccessDecisionManager, AuthorizationChecker, AuthorizationCheckerInterface,
};
use php2rs_rustfony_security_core::user::InMemoryUser;

# fn main() -> Result<(), php2rs_rustfony_security_core::Error> {
let user = InMemoryUser::new(Some("kevin"), Some("pass"), vec!["ROLE_USER".into()], true)?;
let roles = vec!["ROLE_USER".to_owned()];
let token = UsernamePasswordToken::new(user.into_ref(), "main", roles)?;

let storage = Arc::new(TokenStorage::new());
storage.set_token(Some(token.into_ref()))?;
let manager = AccessDecisionManager::new(vec![Box::new(RoleVoter::default())], None);
let checker = AuthorizationChecker::new(storage, Arc::new(manager));

assert!(checker.is_granted(&Value::from("ROLE_USER"), &Value::Null, None)?);
assert!(!checker.is_granted(&Value::from("ROLE_ADMIN"), &Value::Null, None)?);
# Ok(())
# }
```

| Contract | Source | Evidence |
|---|---|---|
| Users: `UserInterface`, `EquatableInterface`, `PasswordAuthenticatedUserInterface` as traits over `PhpObject` (a user is a PHP object with its private properties, so it serializes like PHP's); `InMemoryUser` (`isEqualTo()`, `__toString()`), `InMemoryUserProvider` (`createUser()`, `loadUserByIdentifier()`, `refreshUser()`), `InMemoryUserChecker`, `ChainUserChecker`, `UserCheckerInterface`, `UserProviderInterface` | `User/*.php` | InMemoryUserTest, InMemoryUserProviderTest, InMemoryUserCheckerTest, ChainUserCheckerTest |
| Tokens: `TokenInterface`, `OfflineTokenInterface`, `AbstractToken` (roles, user, attributes, `__serialize()`/`__unserialize()` with upstream's array layout), `UsernamePasswordToken`, `PreAuthenticatedToken`, `RememberMeToken`, `SwitchUserToken` (also its old serialized layout), `NullToken`; the authentication proofs of a token (method of `authentication_method` and time); tokens are PHP objects too and go through `serialize()`/`unserialize()` with the classes that [`php::allow_classes`] allows | `Authentication/Token/*.php`, `Authentication/AuthenticationMethod.php` | AbstractTokenTest, NullTokenTest, PreAuthenticatedTokenTest, RememberMeTokenTest, SwitchUserTokenTest, UsernamePasswordTokenTest |
| `TokenStorage` (`getToken()`, `setToken()`, the initializer and what it throws, `reset()`), `AuthenticationTrustResolver` (also `isAuthenticatedRecently()` and `isAuthenticatedVeryRecently()` on the newest proof, with their lifetimes and a clock) | `Authentication/Token/Storage/TokenStorage.php`, `Authentication/AuthenticationTrustResolver.php` | TokenStorageTest, AuthenticationTrustResolverTest |
| `UsageTrackingTokenStorage` (feature `http-foundation`): `getToken()` marks the main request's session as used while tracking is on | `Authentication/Token/Storage/UsageTrackingTokenStorage.php` | UsageTrackingTokenStorageTest |
| Voters: `VoterInterface` (`ACCESS_*`), `CacheableVoterInterface`, `Vote` (reasons, nested votes, the attribute a re-authentication could grant), `Voter` (string attributes only, upstream's `TypeError`), `RoleVoter`, `RoleHierarchyVoter`, `AuthenticatedVoter` (`IS_AUTHENTICATED*` with `_RECENTLY` and `_VERY_RECENTLY`, `IS_REMEMBERED`, `IS_IMPERSONATOR`, `PUBLIC_ACCESS`, offline tokens), `ClosureVoter` (`\Closure` attributes get an `IsGrantedContext` that symfony-security-http makes, through a `ContextFactory`; a closure is named in the reasons by the name `set_closure_name()` declares for it, `{closure}` otherwise); `RoleHierarchy` (also with `*` placeholders in the parent roles) | `Authorization/Voter/*.php`, `Role/RoleHierarchy.php` | RoleVoterTest, RoleHierarchyVoterTest, AuthenticatedVoterTest, VoterTest, RoleHierarchyTest, ClosureVoterTest (in symfony-security-http's tests) |
| `AccessDecisionManager` (voters filtered and cached by `supportsAttribute()`/`supportsType()`, multiple attributes allowed or refused), `AccessDecision`, strategies `affirmative`, `consensus`, `priority`, `unanimous` (asked for each attribute) | `Authorization/AccessDecisionManager.php`, `Authorization/AccessDecision.php`, `Authorization/Strategy/*.php` | AccessDecisionManagerTest, AffirmativeStrategyTest, ConsensusStrategyTest, PriorityStrategyTest, UnanimousStrategyTest |
| `TokenAuthorizationChecker` (decides for one token) and `AuthorizationChecker` (`isGranted()`, `isGrantedForUser()` with an offline token, also for a guest, the votes of nested calls added to the outer decision) | `Authorization/AuthorizationChecker.php` | AuthorizationCheckerTest |
| Expressions (feature `expression-language`): `ExpressionVoter`, `ExpressionLanguageProvider` (`is_granted()`, `is_authenticated()`, `is_fully_authenticated()`, `is_recently_authenticated()`, `is_very_recently_authenticated()`, `is_remember_me()`, `current_user()`; the variables `token` and `auth_checker`, or services and a request stack) | `Authorization/ExpressionLanguage*.php`, `Authorization/Voter/ExpressionVoter.php` | ExpressionLanguageTest, ExpressionLanguageProviderTest, ExpressionVoterTest, WhenWithSecurityTest |
| Debug: `TraceableAccessDecisionManager` (decision log with the votes `addVoterVote()` adds, strategy, voters); `TraceableVoter` and `VoteEvent` (feature `event-dispatcher`) dispatch each vote as `debug.security.authorization.vote` | `Authorization/TraceableAccessDecisionManager.php`, `Authorization/Voter/TraceableVoter.php`, `Event/VoteEvent.php` | TraceableAccessDecisionManagerTest, TraceableVoterTest |
| Events (feature `event-dispatcher`): `AuthenticationEvent`, `AuthenticationSuccessEvent` and the event names of `AuthenticationEvents` | `Event/AuthenticationEvent.php`, `Event/AuthenticationSuccessEvent.php`, `AuthenticationEvents.php` | AuthenticatorManagerTest (in symfony-security-http's tests) |
| Exceptions: every class in `Exception/` as one [`Error`] with its class, `instanceof`, code, previous, token and user, safe message key and data; `LazyResponseException` (feature `http-foundation`) holds its response | `Exception/*.php` | CustomUserMessageAuthenticationExceptionTest, UserNotFoundExceptionTest |
| `MissingUserProvider` (its constructor throws the `InvalidConfigurationException` of a firewall without a user provider; its methods throw `BadMethodCallException`, `supportsClass()` answers `false`) | `User/MissingUserProvider.php` | symfony-security-bundle MissingUserProviderTest |
| `ChainUserProvider` (each provider in turn; `UserNotFoundException` and `UnsupportedUserException` go on to the next), `AttributesBasedUserProviderInterface`, `OidcUser` (feature `string`: `from_claims()`), `OidcUserProvider` (feature `string`) and `OAuth2User` (constructor arguments bound as PHP binds named and variadic arguments) | `User/ChainUserProvider.php`, `User/AttributesBasedUserProviderInterface.php`, `User/OidcUser.php`, `User/OidcUserProvider.php`, `User/OAuth2User.php` | ChainUserProviderTest, OidcUserTest, OidcUserProviderTest, OAuth2UserTest |
| `MermaidDumper` and `MermaidDirection`: a role hierarchy as a Mermaid flowchart | `Dumper/*.php` | MermaidDumperTest |
| Remember-me (feature `cache`): `PersistentToken`, `InMemoryTokenProvider`, `CacheTokenVerifier` over any PSR-6 pool | `Authentication/RememberMe/*.php` | CacheTokenVerifierTest, InMemoryTokenProviderTest, PersistentTokenTest |
| Signatures (feature `signature`): `SignatureHasher` (the same hashes as PHP, checked on recorded vectors; a purpose keeps the hashes of two uses apart; several secrets for a rotation; a clock) and `ExpiredSignatureStorage` | `Signature/*.php` | SignatureHasherTest, ExpiredSignatureStorageTest, `signature_vectors_test.rs` |
| `UserPassword` constraint (feature `validator`) | `Validator/Constraints/UserPassword.php` | UserPasswordTest |
| `UserPasswordValidator` (feature `validator`): the value must be the token user's password, checked by the user's hasher; empty values and users without password are violations; a user that is not a `PasswordAuthenticatedUserInterface` is a `ConstraintDefinitionException`. The salt of a `LegacyPasswordAuthenticatedUserInterface` is passed on. `user::password_user::PasswordUser` (feature `password-hasher`) gives a user to the hasher factory | `Validator/Constraints/UserPasswordValidator.php` | UserPasswordValidatorTestCase (Symfony 8 cases) |
| Authentication exceptions as PHP objects ([`exception_object::ExceptionObject`]): `serialize()`/`unserialize()` with upstream's `__serialize()` layout, also for the session's last error; the translation files (`resources/translations`, given by `translations::CATALOGUES`) | `Exception/AuthenticationException.php`, `Resources/translations/*.xlf` | CustomUserMessageAuthenticationExceptionTest, UnserializeTrampolineTest, TranslationFilesTest |
| PHP objects of an application as a voter (`voter::VoterObject`, with the `Vote` and its reasons) and as a user (`user::ObjectUser`) | `Authorization/Voter/VoterInterface.php`, `User/UserInterface.php` | security-bundle's recorded `objects-by-name` (15 cases) |
| The user class of an application: `php::unserialize()` and `php::unserialize_session()` know each class of `serialize::declare_class()` and gives upstream's `ErrorException` for another one; a password hasher configured for an interface of the user is found | `ContextListener::safelyUnserialize()`, `PasswordHasherFactory` | `tests/application_user_test.rs` |

Differences from PHP:

- The access decision stacks that upstream's `AuthorizationChecker` and
  `AccessDecisionManager` keep for nested calls are one stack per
  thread: a nested call
  decides on its own `AccessDecision` and the access decision manager
  adds its votes to the outer decision, before the vote of the voter
  that made the call (the same order as PHP).
- The voter of an expression or a closure gets the votes of its checks when
  the expression or the closure is done, not during it.
- `OidcUser::from_claims()` always gives an `OidcUser`: a Rust struct has
  no subclasses.
- A token or a trust resolver without a method that Symfony 8.2 added
  (`getAuthenticationProofs()`, `isAuthenticatedRecently()`, ...) says so
  with `None`; the deprecations are upstream's.
- A Rust error has no PHP file and line: a serialized authentication
  exception holds `''` and `0` for them.

Every upstream test is ported, except the two of `ExpressionLanguageTest`
on a `CompiledExpressionLanguage`. `Role` and `SwitchUserRole` only read
Symfony 4 session payloads and are not ported.
