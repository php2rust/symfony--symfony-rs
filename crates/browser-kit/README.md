<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony BrowserKit

Private workspace crate: a port of `symfony/browser-kit` v8.2.2
(`e6ec80eb`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_browser_kit::{AbstractBrowser, Client, Error, Request, RequestOptions, Response};

/// A client that answers each request with the same page.
struct Static;

impl Client for Static {
    type Request = Request;
    type Response = Response;

    fn do_request(&mut self, _request: &Request) -> Result<Response, Error> {
        Ok(Response::new("<html><a href=\"/next\">next</a></html>", 200, PhpArray::new()))
    }

    fn filter_request(&mut self, request: &Request) -> Result<Request, Error> {
        Ok(request.clone())
    }

    fn filter_response(&mut self, response: &Response) -> Result<Response, Error> {
        Ok(response.clone())
    }
}

let mut browser = AbstractBrowser::new(Static, &PhpArray::new(), None, None);
browser.request("GET", "http://example.com/", RequestOptions::default()).unwrap();
browser.click_link("next", PhpArray::new()).unwrap();
assert_eq!(browser.get_request().unwrap().get_uri(), "http://example.com/next");
```

| Contract | Source | Evidence |
|---|---|---|
| `AbstractBrowser` over a `Client` (`doRequest()`, `filterRequest()`, `filterResponse()`, `getScript()`): absolute URIs from the history or `HTTP_HOST`/`HTTPS`, server parameters, referer, cookies, history, redirects (maximum, method and parameters by status, `back()`/`forward()` skipping redirected requests), meta refresh, `click()`/`clickLink()`/`submit()`/`submitForm()`, `xmlHttpRequest()`, `jsonRequest()`, `wrapContent()`; the `BadMethodCallException` and `LogicException` messages | `AbstractBrowser.php` | AbstractBrowserTest |
| `Cookie`: constructor, `__toString()`, `fromString()` (attributes, `secure` only from an HTTPS URL, `Max-Age`, the seven `expires` formats and the `date_create_immutable()` fallback, URL defaults) | `Cookie.php` | CookieTest |
| `CookieJar`: by domain, path and name; `get()` (most specific), `expire()`, `updateFromSetCookie()` (comma-joined cookies), `allValues()`/`allRawValues()` for a URI (secure only over HTTPS), expired cookies flushed | `CookieJar.php` | CookieJarTest |
| `History`, `Request` (parameters as strings), `Response` (`__toString()`, `getHeader()`, `toArray()` with `JsonException`) | `History.php`, `Request.php`, `Response.php` | HistoryTest, RequestTest, ResponseTest |
| The test constraints `BrowserHasCookie`, `BrowserCookieValueSame`, `BrowserHistoryIsOnFirstPage`, `BrowserHistoryIsOnLastPage` | `Test/Constraint/*.php` | `Tests/Test/Constraint/*` |

## Differences

- `insulate()` refuses (`LogicException`, upstream's message when the
  Process component is not installed): there is no PHP process to send a
  request to. `testInsulatedRequests` is not applicable.
- `getHistory()`, `getCookieJar()` return references to the browser's own
  objects, which stand for upstream's identity (`assertSame`).
- `HttpBrowser` (requests through an `HttpClientInterface`) is in the
  `php2rs-rustfony-browser-kit-http-browser` crate, which can depend on the HTTP
  client without a dependency cycle. `Client::do_request_with_cookie_jar()`
  gives it the browser's cookie jar (`$this->getCookieJar()`).
