# Symfony HttpClient Contracts

Private workspace crate: a port of `symfony/http-client-contracts` v3.7.3
(`35be0019`). MIT; Symfony source copyright Fabien Potencier. Unofficial,
not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `HttpClientInterface::OPTIONS_DEFAULTS` as a php-value array, in upstream's key order, and the `STREAM_CRYPTO_METHOD_TLSv1_*_CLIENT` values | `HttpClientInterface.php` | symfony-http-client's `tests/http_client_trait_test.rs` |
| The exception interfaces as one closed enum, with `instanceof` for the interface and its parents | `Exception/*.php` | symfony-http-client's tests |

The package has no PHPUnit tests upstream. The client, response, chunk and
stream interfaces, and the shared `HttpClientTestCase` with its test
server, come with the first client (symfony-http-client).
