<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony HttpClient Contracts

Private workspace crate: a port of `symfony/http-client-contracts` v3.8.1
(`f9f94260`). MIT; Symfony source copyright Fabien Potencier. Unofficial,
not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `HttpClientInterface::OPTIONS_DEFAULTS` as a php-value array, in upstream's key order, and the `STREAM_CRYPTO_METHOD_TLSv1_*_CLIENT` values | `HttpClientInterface.php` | symfony-http-client's `tests/http_client_trait_test.rs` |
| The exception interfaces as one closed enum, with `instanceof` for the interface and its parents | `Exception/*.php` | symfony-http-client's tests |
| `TestHttpServer::start()` / `stop()` (feature `test-server`): the test server on a port of 127.0.0.1 (`[::1]` for a negative port), restarted when started again | `Test/TestHttpServer.php` | `tests/test_server.rs` |
| The test server answers as `php -S` on the contracts' `index.php` does: status line and reason phrases, header order and the default content type, `$_SERVER`, `$_GET` and `$_POST` (form, multipart, JSON), `ob_gzhandler` (gzip, deflate), flushes and delays, endless answers that stop when the client leaves, PHP's warnings | `Test/Fixtures/web/index.php` | `tests/test_server.rs`: 66 raw requests and 500 status codes recorded from PHP 8.4.27 (`scripts/record.sh http-client-test-server`); answers, pieces and their times match |

The package has no PHPUnit tests upstream. The client, response, chunk and
stream interfaces are in symfony-http-client (their methods return its
exception type). The shared `HttpClientTestCase` comes with the first real
client.

Differences from PHP's server: it runs on a thread of the test process
(no PHP process), and the router is Rust code in place of a directory. A
JSON body that decodes to a string or a number stops PHP's script with an
error; here it counts as no body.
