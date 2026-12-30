<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Security CSRF

Private workspace crate: a port of `symfony/security-csrf` v8.2.0. MIT;
Symfony source and tests copyright Fabien Potencier. No PHP source code
is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_security_csrf::token_storage::{SessionTokenStorage, TokenStorageInterface};
use php2rs_rustfony_security_csrf::{CsrfTokenManager, CsrfTokenManagerInterface, Namespace};

# fn main() -> Result<(), php2rs_rustfony_security_csrf::Error> {
# use symfony_http_foundation::request::{Parameters, Request};
# use symfony_http_foundation::request_stack::RequestStack;
# use symfony_http_foundation::session::Session;
# use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
# let session = Arc::new(Session::new(Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)), None, None, None)?);
# let mut request = Request::new(Parameters::default())?;
# request.set_session(session);
# let request_stack = RequestStack::default();
# request_stack.push(php2rs_compatibility_tools::value::Handle::new(request));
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
| `DelegatingCsrfTokenManager`: each token id goes to the manager a PSR-11 locator holds for it, else to the decorated manager | `DelegatingCsrfTokenManager.php` | DelegatingCsrfTokenManagerTest (2) |
| `UriSafeTokenGenerator` (`random_bytes()` from the OS, URI safe base64 without padding) | `TokenGenerator/*.php` | UriSafeTokenGeneratorTest (3) |
| `SessionTokenStorage` (the request stack's session, started on use; keys `<namespace>/<id>`), `NativeSessionTokenStorage` (`$_SESSION[<namespace>]` of symfony-http-foundation's PHP session, `session_start()` once), `ClearableTokenStorageInterface` | `TokenStorage/*.php` | SessionTokenStorageTest (15), NativeSessionTokenStorageTest (11) |
| `TokenNotFoundException` (a security-core `RuntimeException`), security-core's `InvalidArgumentException` and PHP's `\InvalidArgumentException` as [`Error`] with their class names and `instanceof` | `Exception/TokenNotFoundException.php` | the tests above |
| `SameOriginCsrfTokenManager`: tokens valid by origin (`Sec-Fetch-Site`, `Origin`, `Referer` against the request's scheme and host) or by a double-submitted token (cookie `[__Host-]<name>_<token>`, a header with [`CheckHeader`]), the strategy in a request attribute and checked against the session's previous one, upstream's log messages, a fallback manager for other token ids; the deprecated `clearCookies()`, `persistStrategy()` and `onKernelResponse()`. `SameOriginCsrfListener::on_kernel_response()`: clears the double-submit cookies and keeps the strategy in a started session | `SameOriginCsrfTokenManager.php`, `SameOriginCsrfListener.php` | SameOriginCsrfTokenManagerTest (20), SameOriginCsrfListenerTest (4) |
| Tokens and token managers as PHP values (`values`, Upstream: none): a `CsrfToken` object (private `id` and `value`, stringable) and a manager object (`instanceof CsrfTokenManagerInterface`, the four methods callable by name; one value is one PHP object, so `===` compares managers), token storage objects (`TokenStorageInterface`, and `ClearableTokenStorageInterface` for a storage that is one) and token generator objects | none | values_test (3) |

## Differences

- PHP's `$namespace` of another type than `string|RequestStack|callable|null`
  (an `InvalidArgumentException`) cannot be built: [`Namespace`] is an enum.
- `NativeSessionTokenStorage` writes `$_SESSION[<namespace>]` as a new array
  (PHP's references inside `$_SESSION` are not kept) and overwrites a value
  that is not an array where PHP throws an `Error`.
- `SameOriginCsrfTokenManager` takes its `$checkHeader` as [`CheckHeader`]
  (an enum of the three `CHECK_*` values) and its token ids as a slice.
- PHP's `$usageIndexReference = &$session->getUsageIndex()` (reading and
  writing the session without counting a use) is the session's shared
  usage counter, set to `PHP_INT_MIN` around the read or write; only a
  `Session` has one (`SessionInterface::as_session()`).
