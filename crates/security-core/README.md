# Symfony Security Core

Private workspace crate: a port of `symfony/security-core` v8.1.15
(`2b2a739e`). MIT; Symfony source and tests copyright Fabien
Potencier. No PHP source code is used. Unofficial, not affiliated with or
endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php_value::Value;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authorization::voter::RoleVoter;
use symfony_security_core::authorization::{
    AccessDecisionManager, AuthorizationChecker, AuthorizationCheckerInterface,
};
use symfony_security_core::user::InMemoryUser;

# fn main() -> Result<(), symfony_security_core::Error> {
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
| Tokens: `TokenInterface`, `OfflineTokenInterface`, `AbstractToken` (roles, user, attributes, `__serialize()`/`__unserialize()` with upstream's array layout), `UsernamePasswordToken`, `PreAuthenticatedToken`, `RememberMeToken`, `SwitchUserToken` (also its old serialized layout), `NullToken`; tokens are PHP objects too and go through `serialize()`/`unserialize()` with the classes that [`php::allow_classes`] allows | `Authentication/Token/*.php` | AbstractTokenTest, PreAuthenticatedTokenTest, RememberMeTokenTest, SwitchUserTokenTest, UsernamePasswordTokenTest |
| `TokenStorage` (`getToken()`, `setToken()`, the initializer and what it throws, `reset()`), `AuthenticationTrustResolver` | `Authentication/Token/Storage/TokenStorage.php`, `Authentication/AuthenticationTrustResolver.php` | TokenStorageTest, AuthenticationTrustResolverTest |
| `UsageTrackingTokenStorage` (feature `http-foundation`): `getToken()` marks the main request's session as used while tracking is on | `Authentication/Token/Storage/UsageTrackingTokenStorage.php` | UsageTrackingTokenStorageTest |
| Voters: `VoterInterface` (`ACCESS_*`), `CacheableVoterInterface`, `Vote` (reasons), `Voter` (string attributes only, upstream's `TypeError`), `RoleVoter`, `RoleHierarchyVoter`, `AuthenticatedVoter` (`IS_AUTHENTICATED*`, `IS_REMEMBERED`, `IS_IMPERSONATOR`, `PUBLIC_ACCESS`, offline tokens), `ClosureVoter` (`\Closure` attributes get an `IsGrantedContext` that symfony-security-http makes, through a `ContextFactory`; a closure is named in the reasons by the name `set_closure_name()` declares for it, `{closure}` otherwise); `RoleHierarchy` | `Authorization/Voter/*.php`, `Role/RoleHierarchy.php` | RoleVoterTest, RoleHierarchyVoterTest, AuthenticatedVoterTest, VoterTest, RoleHierarchyTest, ClosureVoterTest (in symfony-security-http's tests) |
| `AccessDecisionManager` (voters filtered and cached by `supportsAttribute()`/`supportsType()`, multiple attributes allowed or refused), `AccessDecision`, strategies `affirmative`, `consensus`, `priority`, `unanimous` (asked for each attribute) | `Authorization/AccessDecisionManager.php`, `Authorization/AccessDecision.php`, `Authorization/Strategy/*.php` | AccessDecisionManagerTest, AffirmativeStrategyTest, ConsensusStrategyTest, PriorityStrategyTest, UnanimousStrategyTest |
| `TokenAuthorizationChecker` (decides for one token) and `AuthorizationChecker` (`isGranted()`, `isGrantedForUser()` with an offline token, the votes of nested calls added to the outer decision) | `Authorization/AuthorizationChecker.php` | AuthorizationCheckerTest |
| Debug: `TraceableAccessDecisionManager` (decision log with the votes `addVoterVote()` adds, strategy, voters); `TraceableVoter` and `VoteEvent` (feature `event-dispatcher`) dispatch each vote as `debug.security.authorization.vote` | `Authorization/TraceableAccessDecisionManager.php`, `Authorization/Voter/TraceableVoter.php`, `Event/VoteEvent.php` | TraceableAccessDecisionManagerTest, TraceableVoterTest |
| Events (feature `event-dispatcher`): `AuthenticationEvent`, `AuthenticationSuccessEvent` and the event names of `AuthenticationEvents` | `Event/AuthenticationEvent.php`, `Event/AuthenticationSuccessEvent.php`, `AuthenticationEvents.php` | AuthenticatorManagerTest (in symfony-security-http's tests) |
| Exceptions: every class in `Exception/` as one [`Error`] with its class, `instanceof`, code, previous, token and user, safe message key and data; `LazyResponseException` (feature `http-foundation`) holds its response | `Exception/*.php` | CustomUserMessageAuthenticationExceptionTest, UserNotFoundExceptionTest |
| `MissingUserProvider` (its constructor throws the `InvalidConfigurationException` of a firewall without a user provider; its methods throw `BadMethodCallException`, `supportsClass()` answers `false`) | `User/MissingUserProvider.php` | symfony-security-bundle MissingUserProviderTest |
| `ChainUserProvider` (each provider in turn; `UserNotFoundException` and `UnsupportedUserException` go on to the next), `AttributesBasedUserProviderInterface`, `OidcUser` and `OAuth2User` (constructor arguments bound as PHP binds named and variadic arguments) | `User/ChainUserProvider.php`, `User/AttributesBasedUserProviderInterface.php`, `User/OidcUser.php`, `User/OAuth2User.php` | ChainUserProviderTest, OidcUserTest, OAuth2UserTest |
| `MermaidDumper` and `MermaidDirection`: a role hierarchy as a Mermaid flowchart | `Dumper/*.php` | MermaidDumperTest |
| Remember-me (feature `cache`): `PersistentToken`, `InMemoryTokenProvider`, `CacheTokenVerifier` over any PSR-6 pool | `Authentication/RememberMe/*.php` | CacheTokenVerifierTest, InMemoryTokenProviderTest, PersistentTokenTest |
| Signatures (feature `signature`): `SignatureHasher` (the same hashes as PHP, checked on recorded vectors; a purpose keeps the hashes of two uses apart) and `ExpiredSignatureStorage` | `Signature/*.php` | SignatureHasherTest, ExpiredSignatureStorageTest, `signature_vectors_test.rs` |
| `UserPassword` constraint (feature `validator`) | `Validator/Constraints/UserPassword.php` | UserPasswordTest |
| `UserPasswordValidator` (feature `validator`): the value must be the token user's password, checked by the user's hasher; empty values and users without password are violations; a user that is not a `PasswordAuthenticatedUserInterface` is a `ConstraintDefinitionException`. The salt of a `LegacyPasswordAuthenticatedUserInterface` is passed on. `user::password_user::PasswordUser` (feature `password-hasher`) gives a user to the hasher factory | `Validator/Constraints/UserPasswordValidator.php` | UserPasswordValidatorTestCase (Symfony 8 cases) |
| Authentication exceptions as PHP objects ([`exception_object::ExceptionObject`]): `serialize()`/`unserialize()` with upstream's `__serialize()` layout, also for the session's last error; the translation files (`resources/translations`, given by `translations::CATALOGUES`) | `Exception/AuthenticationException.php`, `Resources/translations/*.xlf` | CustomUserMessageAuthenticationExceptionTest, UnserializeTrampolineTest, TranslationFilesTest |

Differences from PHP:

- The access decision stacks that upstream's `AuthorizationChecker` and
  `AccessDecisionManager` keep for nested calls are one stack per
  thread: a nested call
  decides on its own `AccessDecision` and the access decision manager
  adds its votes to the outer decision, before the vote of the voter
  that made the call (the same order as PHP).
- A Rust error has no PHP file and line: a serialized authentication
  exception holds `''` and `0` for them.

Every upstream test is ported. Classes that no test of this crate uses
are not yet: `Role` and `SwitchUserRole`.
