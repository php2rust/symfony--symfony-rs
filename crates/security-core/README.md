# Symfony Security Core

Private workspace crate: a port of `symfony/security-core` (upstream
commit 41968f1). MIT; Symfony source and tests copyright Fabien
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
| Voters: `VoterInterface` (`ACCESS_*`), `CacheableVoterInterface`, `Vote` (reasons), `Voter` (string attributes only, upstream's `TypeError`), `RoleVoter`, `RoleHierarchyVoter`, `AuthenticatedVoter` (`IS_AUTHENTICATED*`, `IS_REMEMBERED`, `IS_IMPERSONATOR`, `PUBLIC_ACCESS`, offline tokens), `ClosureVoter` (`\Closure` attributes get an `IsGrantedContext` that symfony-security-http makes, through a `ContextFactory`; a Rust closure is named `{closure}` in the reasons); `RoleHierarchy` | `Authorization/Voter/*.php`, `Role/RoleHierarchy.php` | RoleVoterTest, RoleHierarchyVoterTest, AuthenticatedVoterTest, VoterTest, RoleHierarchyTest, ClosureVoterTest (in symfony-security-http's tests) |
| `AccessDecisionManager` (voters filtered and cached by `supportsAttribute()`/`supportsType()`, multiple attributes allowed or refused), `AccessDecision`, strategies `affirmative`, `consensus`, `priority`, `unanimous` | `Authorization/AccessDecisionManager.php`, `Authorization/AccessDecision.php`, `Authorization/Strategy/*.php` | AccessDecisionManagerTest, AffirmativeStrategyTest, ConsensusStrategyTest, PriorityStrategyTest, UnanimousStrategyTest |
| `AuthorizationChecker` (`isGranted()`, `isGrantedForUser()` with an offline token) | `Authorization/AuthorizationChecker.php` | AuthorizationCheckerTest |
| Debug: `TraceableAccessDecisionManager` (decision log with the votes `addVoterVote()` adds, strategy, voters); `TraceableVoter` and `VoteEvent` (feature `event-dispatcher`) dispatch each vote as `debug.security.authorization.vote` | `Authorization/TraceableAccessDecisionManager.php`, `Authorization/Voter/TraceableVoter.php`, `Event/VoteEvent.php` | TraceableAccessDecisionManagerTest, TraceableVoterTest |
| Exceptions: every class in `Exception/` as one [`Error`] with its class, `instanceof`, code, previous, token and user, safe message key and data; `LazyResponseException` (feature `http-foundation`) holds its response | `Exception/*.php` | CustomUserMessageAuthenticationExceptionTest, UserNotFoundExceptionTest |

Differences from PHP:

- The access decision stack that upstream keeps for nested `isGranted()`
  calls is kept per `AuthorizationChecker` and per
  `AccessDecisionManager`; the two do not share one stack.

Not ported (their tests stay `pending`): `ExpressionLanguage` and
`ExpressionVoter`, `ClosureVoter`, the `Traceable*` decorators,
`MermaidDumper`, `Signature/*`, remember-me token providers and
verifiers, `ChainUserProvider`, the OAuth2
and OIDC users, the `UserPassword` validator constraint, the translation
files, and serialization of the custom-message exceptions.
