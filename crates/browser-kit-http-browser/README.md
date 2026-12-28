# Symfony BrowserKit HttpBrowser

Private workspace crate: a port of `HttpBrowser` from `symfony/browser-kit`
v8.1.9 (`90f77a84`). MIT; Symfony source and tests copyright Fabien
Potencier. No PHP source code is used. Unofficial, not affiliated with or
endorsed by Symfony or PHP.

It is a crate of its own because `php2rs-rustfony-http-kernel` depends on
`php2rs-rustfony-browser-kit`, and `php2rs-rustfony-http-client` (with its data collector)
depends on `php2rs-rustfony-http-kernel`.

```rust
use php2rs_compatibility_tools::value::PhpArray;
use symfony_browser_kit::RequestOptions;
use php2rs_rustfony_browser_kit_http_browser::HttpBrowser;
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

let client = MockHttpClient::new(
    ResponseFactory::response(MockResponse::new("<html><p>hi</p></html>", PhpArray::new())),
    None,
);
let mut browser = HttpBrowser::browser(client, None, None);
let crawler = browser
    .request("GET", "http://example.com/", RequestOptions::default())
    .unwrap();
assert_eq!(crawler.filter("p").unwrap().text(None, true).unwrap(), "hi");
```

| Contract | Source | Evidence |
|---|---|---|
| `HttpBrowser` over an `HttpClientInterface` (default `HttpClient::create()`): headers from the `HTTP_*` and `CONTENT_*` server parameters and the cookie jar; the body (none for `GET`/`HEAD` without a content type, the content as given or as a `TextPart`, a `FormDataPart` stream for uploaded files, else a URL-encoded form); `max_redirects` 0; the response as a BrowserKit `Response` | `HttpBrowser.php` | HttpBrowserTest, and the AbstractBrowserTest tests it inherits |

## Differences

- A multipart body is a `BodyCallback` (symfony-http-client's streamed
  body) that gives the parts' pieces, where upstream passes a generator.
- The checks for a missing HttpClient or Mime component have no
  counterpart: both are always linked.
- `insulate()` refuses, as in symfony-browser-kit: `testInsulatedRequests`
  is not applicable.
