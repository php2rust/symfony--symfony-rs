<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-psr-http-message-bridge

Port of [symfony/psr-http-message-bridge](https://github.com/symfony/psr-http-message-bridge)
v8.2.2: HttpFoundation requests and responses to PSR-7 ones
(`PsrHttpFactory`) and back (`HttpFoundationFactory`), over the
psr-http-message traits and the nyholm/psr7 port.

- `PsrHttpFactory::new()` uses nyholm's `Psr17Factory` for every factory
  (upstream discovers one); `with_factories()` takes them one by one.
- The bridge's `UploadedFile` is HttpFoundation's `UploadedFile` of the
  bridge subclass: `move()` moves the PSR-7 file.
- A PSR-7 message given to or returned by a controller is a PHP object:
  `ServerRequestObject` and `ResponseObject`, of the implementation's
  class (`MessageClass`).
- Feature `http-kernel`: `PsrServerRequestResolver` (a value resolver for
  arguments typed `ServerRequestInterface`, `RequestInterface` or
  `MessageInterface`) and `PsrResponseListener` (`kernel.view`: a
  `ResponseObject` controller result becomes the response).

| Upstream tests | Ported | N/A | Pending |
|---:|---:|---:|---:|
| 38 | 37 | 1 | 0 |

N/A: `PsrHttpFactoryTest::testCreateRequestWithUnsupportedProtocolVersion`
(`withProtocolVersion()` cannot throw in the Rust PSR-7 traits).
`ControllerTest` runs on an `HttpKernel` configured like the fixture
kernel (routes, the value resolver and the listener), without
FrameworkBundle.

```rust
use php2rs_rustfony_psr_http_message_bridge::{HttpFoundationFactory, PsrHttpFactory};

let _ = PsrHttpFactory::new();
let _ = HttpFoundationFactory::default();
```
