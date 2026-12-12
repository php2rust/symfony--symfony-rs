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
storage.set_token(Some(UsernamePasswordToken::new(user, "main", vec![])?.into_ref()));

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
| `IsGrantedAttributeListener`: the `kernel.controller_arguments.IsGranted` attribute event and the internal `onKernelControllerArguments()` (`IsGranted` attributes and subclasses by `instanceof`), subjects from the named arguments (`RuntimeException` for a missing one), `AccessDeniedException` with attributes, subject and access decision, or `HttpException` with the attribute's status code | `EventListener/IsGrantedAttributeListener.php` | IsGrantedAttributeListenerTest (21 of 27) |
| `#[CurrentUser]` (a `ValueResolver` attribute) and `UserValueResolver`: the token's user for a `UserInterface` argument or one with the attribute, the default value or `null` without a user, `AccessDeniedException` for no user or a user of another type (union types too) | `Attribute/CurrentUser.php`, `Controller/UserValueResolver.php` | UserValueResolverTest (13) |

Not ported: `Expression` and closure attributes and subjects of
`#[IsGranted]` (no expression language in security-core yet; six
IsGrantedAttributeListenerTest tests and the expression cases of
`testAccessDeniedMessages` stay out), and the rest of the component
(firewall, authenticators, logout, remember-me, login links, ...).

The kernel sees a security-core exception (`AccessDeniedException`, ...)
as a plain `\Exception` until the firewall's `ExceptionListener` is
ported.
