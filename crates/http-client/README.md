# Symfony HttpClient

Private workspace crate: a port of `symfony/http-client` v8.1.9
(`f892301d`). MIT; Symfony source copyright Fabien Potencier. Unofficial,
not affiliated with or endorsed by Symfony.

This stage holds the request checks that every client shares,
`MockHttpClient` with its responses, and the response event loop that
every transport uses. A real transport and the decorator clients come in
the next stages.

| Contract | Source | Evidence |
|---|---|---|
| `prepareRequest()`: method check; options merged with the defaults (`mergeDefaultOptions()`: headers, `resolve`, `query` not inherited, `extra`, "Unsupported option ... did you mean" with Levenshtein alternatives); `buffer`, `json`, `body`, `peer_fingerprint`, `crypto_method`, `on_progress`, `auth_basic` and `auth_bearer` checks with upstream's messages; `Authorization`, `Accept`, `Content-Type` and `Content-Length` headers; a chunked string body decoded; the URL parsed and resolved against `base_uri` with the default query; `timeout` (60 s, a negative value is two days), `max_duration`, `max_connect_duration`, `http_version` | `HttpClientTrait.php` | `tests/http_client_trait_test.rs`; `json` and unknown-option cases checked against PHP 8.4.27 |
| `normalizeHeaders()`, `normalizeBody()` (strings, closures, stream resources; form arrays URL-encoded or as a multipart body pulled in pieces, objects cast to their public properties), `dechunk()`, `normalizePeerFingerprint()`, `jsonEncode()`, `parseUrl()` (backslash, control character and scheme checks, IDN hosts, default ports dropped, RFC 3986 percent-encoding fixed), `resolveUrl()`, `removeDotSegments()`, `mergeQueryString()`, `shouldBuffer()` | `HttpClientTrait.php` | `tests/http_client_trait_test.rs`; the multipart body of a file stream checked against PHP 8.4.27 |
| `HttpOptions`: every setter and `toArray()` | `HttpOptions.php` | `tests/http_options_test.rs` |
| `Dechunker`: the chunked transfer coding, in any pieces, with upstream's errors | `Internal/Dechunker.php` | `tests/dechunker_test.rs` |
| The exceptions (`InvalidArgument`, `Transport`, `Timeout`, `Json`, `EventSource`, `Client`, `Redirection`, `Server`), with `instanceof` for their PHP parents and the contract interfaces, `getPrevious()`, and the HTTP exception message from the status line or the `hydra:`/`title`/`detail` fields of a JSON error body (only the first 32 KiB, so an unbuffered body stays readable) | `Exception/*.php` | `tests/http_exception_trait_test.rs` |
| `ResponseInterface`, `ChunkInterface`, `HttpClientInterface`, `ResponseStreamInterface` | `symfony/http-client-contracts` | the tests below |
| `DataChunk`, `FirstChunk`, `LastChunk`, `InformationalChunk`, `ErrorChunk` (an error chunk that nobody read throws when the stream moves on, as its PHP destructor does) | `Chunk/*.php` | `tests/mock_http_client_test.rs` |
| The response event loop: `stream()` with idle timeouts, `getStatusCode()`, `getHeaders()`, `getContent()` with and without buffering, `toArray()` with upstream's JSON messages, `cancel()`, `getInfo()`, the `buffer` callback | `Response/TransportResponseTrait.php`, `Response/CommonResponseTrait.php` | `tests/mock_response_test.rs`, `tests/mock_http_client_test.rs` |
| `MockResponse` (string or piece bodies, an error piece, `fromRequest()`, `fromFile()`, the request it got, simulated `total_time`, `on_progress`), `JsonMockResponse` | `Response/MockResponse.php`, `Response/JsonMockResponse.php` | `tests/mock_response_test.rs`, `tests/json_mock_response_test.rs` |
| `MockHttpClient`: a response, a callback or a sequence as the factory; request count, `reset()`, `setResponseFactory()`, `withOptions()`; upstream's errors for an empty or exhausted factory or a value that is no response | `MockHttpClient.php` | `tests/mock_http_client_test.rs` (its own 16 tests; the inherited `HttpClientTestCase` tests come with the test server) |

Differences from PHP, for input that Rust code cannot give or that
php-value does not model (details in `src/http_client_trait.rs`):

- A callable is a `\Closure` object (php-value's `Closure`, or this
  crate's `BodyCallback` for a streamed body); generators, iterators,
  function names and `[object, method]` arrays are not callables here.
- php-value's streams have no contexts, so a multipart file part takes
  its file name from the stream URI only. For this reason
  `testNormalizeBodyMultipart` stays pending, and so does
  `testNormalizeBodyMultipartForwardStream` (group `network`, needs a
  client).
- Multipart boundaries and stream keys are fresh random bytes (PHP chains
  xxh128 hashes from a random seed).
- `idn_to_ascii()` is UTS #46 from the `idna` crate; PHP's `intl`
  extension is taken as loaded. A file part's content type is guessed with
  symfony-mime, as when `symfony/mime` is installed.
- `getProxy()` is not ported yet: it comes with the first transport.
- A PHP generator body is an iterator of `Result` pieces: a throw in the
  generator, or an exception object in the body, is an `Err` piece.
- PHP destructors run when the last reference goes; Rust has no throwing
  destructors, so `do_destruct()` is an explicit call and a stream checks
  each error chunk it gave out.
