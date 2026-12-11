# Symfony Security CSRF

Private workspace crate: a port of `symfony/security-csrf` v8.1.9. MIT;
Symfony source and tests copyright Fabien Potencier. No PHP source code
is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use symfony_security_csrf::token_storage::{SessionTokenStorage, TokenStorageInterface};
use symfony_security_csrf::{CsrfTokenManager, CsrfTokenManagerInterface, Namespace};

# fn main() -> Result<(), symfony_security_csrf::Error> {
# use symfony_http_foundation::request::{Parameters, Request};
# use symfony_http_foundation::request_stack::RequestStack;
# use symfony_http_foundation::session::Session;
# use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
# let session = Arc::new(Session::new(Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)), None, None, None)?);
# let mut request = Request::new(Parameters::default())?;
# request.set_session(session);
# let request_stack = RequestStack::default();
# request_stack.push(php_value::Handle::new(request));
let storage: Arc<dyn TokenStorageInterface> =
    Arc::new(SessionTokenStorage::new(request_stack, None));
let manager = CsrfTokenManager::new(None, Some(storage), Namespace::from(""));

let token = manager.get_token("form")?;
assert!(manager.is_token_valid(&token)?);
# Ok(())
# }
```

| Contract | Source | Evidence |
|---|---|---|
| `CsrfToken` (a `null` value is `''`; `__toString()` is `Display`) | `CsrfToken.php` | CsrfTokenManagerTest |
| `CsrfTokenManager`: the namespace (`$_SERVER['HTTPS']` of this thread's http-foundation superglobals, a `RequestStack`'s main request, a callable or a string: [`Namespace`]), tokens kept in the storage and given out randomized (`xxh128` prefix, key and XOR-ed value in URI safe base64), legacy plain tokens still valid, `hash_equals()` | `CsrfTokenManager.php`, `CsrfTokenManagerInterface.php` | CsrfTokenManagerTest (56) |
| `UriSafeTokenGenerator` (`random_bytes()` from the OS, URI safe base64 without padding) | `TokenGenerator/*.php` | UriSafeTokenGeneratorTest (3) |
| `SessionTokenStorage` (the request stack's session, started on use; keys `<namespace>/<id>`), `NativeSessionTokenStorage` (`$_SESSION[<namespace>]` of symfony-http-foundation's PHP session, `session_start()` once), `ClearableTokenStorageInterface` | `TokenStorage/*.php` | SessionTokenStorageTest (15), NativeSessionTokenStorageTest (11) |
| `TokenNotFoundException` (a security-core `RuntimeException`), security-core's `InvalidArgumentException` and PHP's `\InvalidArgumentException` as [`Error`] with their class names and `instanceof` | `Exception/TokenNotFoundException.php` | the tests above |
| Tokens and token managers as PHP values (`values`, Upstream: none): a `CsrfToken` object (private `id` and `value`, stringable) and a manager object (`instanceof CsrfTokenManagerInterface`, the four methods callable by name; one value is one PHP object, so `===` compares managers) | none | values_test (3) |

## Differences

- PHP's `$namespace` of another type than `string|RequestStack|callable|null`
  (an `InvalidArgumentException`) cannot be built: [`Namespace`] is an enum.
- `NativeSessionTokenStorage` writes `$_SESSION[<namespace>]` as a new array
  (PHP's references inside `$_SESSION` are not kept) and overwrites a value
  that is not an array where PHP throws an `Error`.
- `SameOriginCsrfTokenManager` and `SameOriginCsrfListener` are not ported
  yet: SameOriginCsrfTokenManagerTest (20) and SameOriginCsrfListenerTest (4)
  stay pending.
