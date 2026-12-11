# Symfony HttpClient

Private workspace crate: a port of `symfony/http-client` v8.1.9
(`f892301d`). MIT; Symfony source copyright Fabien Potencier. Unofficial,
not affiliated with or endorsed by Symfony.

This stage holds the request checks that every client shares,
`MockHttpClient` with its responses, the response event loop that every
transport uses, `NativeHttpClient`, the real transport on a port of
PHP's `http://` stream wrapper, `CurlHttpClient` on libcurl (the `curl`
crate), `ScopingHttpClient`, the `HttpClient` factory and the decorator
clients.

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
| `MockResponse::destruct()`: `__destruct()`, then the idle-timeout `ErrorChunk` left unread in the body throws, as freeing it does in PHP | `Response/MockResponse.php`, `Chunk/ErrorChunk.php` | `testResolve` of `tests/mock_http_client_test.rs` |
| `MockResponse` (string or piece bodies, an error piece, `fromRequest()`, `fromFile()`, the request it got, simulated `total_time`, `on_progress`), `JsonMockResponse` | `Response/MockResponse.php`, `Response/JsonMockResponse.php` | `tests/mock_response_test.rs`, `tests/json_mock_response_test.rs` |
| `MockHttpClient`: a response, a callback or a sequence as the factory; request count, `reset()`, `setResponseFactory()`, `withOptions()`; upstream's errors for an empty or exhausted factory or a value that is no response | `MockHttpClient.php` | `tests/mock_http_client_test.rs`: its own 16 tests, and the 85 tests it inherits from both `HttpClientTestCase`s with the clients of its `getHttpClient()` (canned responses, a stub, or responses a `NativeHttpClient` completed) |
| `getProxy()`: the `proxy` option or the `http_proxy`/`https_proxy`/`all_proxy` variables, `no_proxy` rules, proxy credentials | `HttpClientTrait.php` | `testProxy`, `testNoProxy` below |
| PHP's `http://` stream wrapper as `NativeHttpClient` uses it: the request head (header order, `Host`, `Connection: close`, `Content-Length`, the default `Content-Type` with its notice, `Authorization` from the URL's user info), proxies with `request_fulluri` and `CONNECT`, the answer head (1xx answers dropped, folded headers, partial head on timeout), raw chunked bodies, the `CONNECT` and `PROGRESS` notifications, PHP's warning texts; TLS with `verify_peer`, `verify_peer_name`, `cafile`, `capath`, `local_cert`, `local_pk`, `peer_fingerprint`, `crypto_method`, `capture_peer_cert_chain` (with `verify_peer` off, any certificate, X.509 v1 too, whose key signs the handshake); `bindto` | PHP's `http://` wrapper (no PHP source; recorded) | `tests/native_wrapper_test.rs` on 46 cases recorded from PHP 8.4.27 (`scripts/record.sh http-client-native-wrapper`) |
| `NativeHttpClient` and `NativeResponse`: requests opened one at a time and read concurrently, the request headers it adds, its own redirects (`max_redirects`, POST to GET, `Authorization` and `Cookie` dropped for another host), DNS resolution with a per-client cache and `resolve`, proxies, `on_progress`, `max_duration`, `max_connect_duration`, `pause_handler`, `max_host_connections`, gzip answers decoded unless the caller set `Accept-Encoding`, the `debug` info, `reset()`, `withOptions()` | `NativeHttpClient.php`, `Response/NativeResponse.php`, `Internal/NativeClientState.php` | `tests/native_http_client_test.rs`: the 59 tests of http-client-contracts' `HttpClientTestCase` that upstream runs for this client, and 39 of http-client's own `HttpClientTestCase` (`tests/component_http_client_test_case.rs`; `TestRedirectServer` in `tests/test_redirect_server.rs`), against the Rust test servers |
| `CurlHttpClient`, `CurlResponse` and `CurlClientState` on libcurl 8.22 (the `curl` crate, built with its bundled libcurl, OpenSSL, HTTP/2 and NTLM): every request option mapped to its `CURLOPT_*` (with upstream's "Curl option ... is not supported." and `extra.curl` checks), concurrent transfers in one curl multi handle on a worker thread, redirects (`max_redirects`, POST to GET, `Authorization` and `Cookie` dropped for another host, `Host` and `resolve` kept), proxies with the HTTPS-proxy check, `auth_ntlm` (NTLM turned on by the workspace's `CFLAGS`, see below) with the fresh-connection retry for an origin that lost its NTLM state, `pause_handler`, `on_progress`, `max_duration`, `max_connect_duration`, retries of reused connections that the server closed, `http_version` (HTTP/3 asked only where curl has it), a DNS cache per client, `bindto` with a host, port or Unix socket, the `curl_getinfo()` info (keys and value types recorded from PHP 8.4.27) and the `debug` info as libcurl's verbose output, `reset()`, `withOptions()` that shares the client state | `CurlHttpClient.php`, `Response/CurlResponse.php`, `Internal/CurlClientState.php` | `tests/curl_http_client_test.rs`: the 59 tests of http-client-contracts' `HttpClientTestCase` and the 39 of http-client's own, and the class's 32 tests (`testProxyFromProcessEnvIsNotUsed` runs a child test process with `http_proxy` set); `tests/curl_client_state_test.rs` (2 tests), `tests/curl_response_test.rs` (1 test) |
| `toStream()` (of `NativeResponse` and `MockResponse`) and `StreamWrapper::createResource()`: the body as a PHP stream, read from the response's buffer when it has one, else from its chunks; blocking and non-blocking reads, `SEEK_SET`, `SEEK_CUR` and `SEEK_END` seeks that wait for the body, `getResponse()`, `stream_stat()` with `Content-Length` and `Last-Modified`; PHP's stream functions on a user stream wrapper (`fread()`, `fgets()`, `feof()`, `ftell()`, `fseek()`, `rewind()`, `stream_get_contents()`, `stream_copy_to_stream()`, `stream_set_blocking()`, `stream_set_timeout()`) | `Response/StreamWrapper.php`, `Response/CommonResponseTrait.php`; PHP's stream layer (no PHP source; recorded) | the 8 stream tests of `tests/native_http_client_test.rs`; `tests/user_stream_test.rs` on 15 cases recorded from PHP 8.4.27 (`scripts/record.sh http-client-user-stream`) |
| `AsyncResponse`, `AsyncContext` and `AsyncDecoratorTrait`: a response that wraps another one and passes its chunks through a passthru (`getStatusCode()`, `getHeaders()`, `getContent()`, `toArray()`, `toStream()`, `cancel()`, `getInfo()` with `previous_info` and the joined `debug`, the destructor); the context's `getStatusCode()`, `getHeaders()`, `createChunk()`, `pause()`, `cancel()`, `getInfo()`, `setInfo()`, `replaceRequest()` (with `max_duration` left), `replaceResponse()` and `passthru()`; the stream over many async responses with its checks (a consumed wrapped response, a swallowed last chunk, content before the first chunk, chunks after the last one) | `Response/AsyncResponse.php`, `Response/AsyncContext.php`, `AsyncDecoratorTrait.php`, `Response/ResponseStream.php` | `tests/async_decorator_trait_test.rs`: the 14 tests of `AsyncDecoratorTraitTest` and the 100 tests it inherits from `NativeHttpClientTest`; `tests/async_response_test.rs` (4 tests, with `MockHttpClient`) |
| `NoPrivateNetworkHttpClient`: requests to private networks blocked (the standard private subnets or given ones, an allow list), the host checked before the request and before each followed redirect, the `primary_ip` checked from `on_progress`; a DNS cache shared by clones; `reset()`, `withOptions()`. `DnsResolvingHttpClient`: host names resolved by a given resolver (`resolve` option), on the request and on each redirect; `reset()` forwarded to the resolver. `FollowRedirectsTrait`: redirects followed in an `AsyncResponse` passthru (POST to GET, content headers dropped, `Authorization`, `Cookie` and `Host` dropped for another origin, `redirect_count`) | `NoPrivateNetworkHttpClient.php`, `DnsResolvingHttpClient.php`, `Internal/FollowRedirectsTrait.php` | `tests/no_private_network_http_client_test.rs` (its 7 tests), `tests/dns_resolving_http_client_test.rs` (its 8 tests), and the 6 `testNoPrivateNetwork*` tests of http-client's `HttpClientTestCase` for `NativeHttpClient` and `AsyncDecoratorTrait` |
| `filter_var($ip, FILTER_VALIDATE_IP, $flags)` with the family flags, `FILTER_FLAG_NO_PRIV_RANGE` and `FILTER_FLAG_NO_RES_RANGE` (php-value's `filter_var()` has no IP filter) | PHP's filter extension (no PHP source; recorded) | `tests/filter_ip_test.rs` on 776 cases recorded from PHP 8.4.27 (`scripts/record.sh http-client-filter-ip`) |
| `RetryableHttpClient`: failing requests retried in an `AsyncResponse` passthru as the strategy decides (on the headers, on the body, or on a transport error; DNS failures always retried), the first chunk and body held back while the strategy waits for the body, `Retry-After` (seconds or a date) before the strategy's delay, `max_retries` (constructor, option, `withOptions()`), a list of base URIs tried in turn (a nested list picked at random), `retry_count`, the `Try #{count} after {delay}ms` log. `GenericRetryStrategy`: status codes with or without methods, exponential delay, max delay and jitter | `RetryableHttpClient.php`, `Retry/GenericRetryStrategy.php`, `Retry/RetryStrategyInterface.php` | `tests/retryable_http_client_test.rs` (19 of its 20 tests; `testCancelOnTimeout` is skipped upstream for `NativeHttpClient`), `tests/generic_retry_strategy_test.rs` (4 tests), `testRetryableHttpClientIntegration`, and the 2 `testDoesNotThrowOnDestruct*` tests of http-client's `HttpClientTestCase` for `NativeHttpClient` and `AsyncDecoratorTrait` |
| `TraceableHttpClient`: each request traced with its method, URL, options (without `body` and `json` when `extra.trace_content` is false), the info its `on_progress` sees and the body read; `getTracedRequests()`, `reset()`, traces shared by `withOptions()`; a stopwatch event `{method} {url}` in category `http_client` that laps on each chunk and stops on the last chunk, an error or the destructor. `TraceableResponse`: status-code exceptions checked before decoding, `stream()` that gives the traceable responses back, `toStream()` | `TraceableHttpClient.php`, `Response/TraceableResponse.php` | `tests/traceable_http_client_test.rs` (all 12 tests) |
| `EventSourceHttpClient`: `connect()` with the event-stream headers and no buffering; `text/event-stream` bodies split into `ServerSentEvent` chunks (comment-only blocks as data chunks), the content type checked on the first chunk (`EventSourceException`), reconnection after a transport error with `Last-Event-ID` and the reconnection time (`retry` field), `last_event_id` and `reconnection_time` infos, the first chunk given once. `ServerSentEvent`: the `id`, `event`, `data` and `retry` fields, BOM removed, `getArrayData()` with its `JsonException` messages | `EventSourceHttpClient.php`, `Chunk/ServerSentEvent.php`, `Exception/EventSourceException.php` | `tests/event_source_http_client_test.rs` (all 5 tests), `tests/server_sent_event_test.rs` (all 8 tests) |
| `UriTemplateHttpClient`: the `vars` option (checked to be an array) merged over the default vars, as PHP's spread does, and the URL expanded by the given expander when vars are left; `withOptions()` adds to the default vars; `vars` never reaches the decorated client. No vendor expander is ported: without an expander, upstream's `LogicException` | `UriTemplateHttpClient.php` | `tests/uri_template_http_client_test.rs` (all 7 tests) |
| `HarFileResponseFactory`: a `MockHttpClient` factory that answers with the first entry of a HAR file whose method, URL and (when the request has one) body match; base64 bodies decoded; headers, status, URL and `start_time` (`strtotime()` of `startedDateTime`) as the response info; upstream's exceptions for a missing file, invalid JSON, an unsupported encoding and no match | `Test/HarFileResponseFactory.php` | `tests/har_file_response_factory_test.rs` (all 4 tests, on upstream's fixtures in `tests/Fixtures/har`) |
| `CachingHttpClient`: an RFC 9111 HTTP cache over a tag-aware PSR-6 pool (shared or private cache, `max_ttl`); keys from the method, URL and the headers that change the answer, `Vary` with its own key, `no-store`, `private`, `Authorization` and `Set-Cookie` rules, explicit (`max-age`, `s-maxage`, `Expires` with `Date`) and heuristic (10% of `Last-Modified`) freshness, `Age`, `stale-while-revalidate` and `stale-if-error`, `must-revalidate` (504 on failure), revalidation with `If-None-Match` and `If-Modified-Since` and the 304 metadata merged in, the client's own conditional headers, unsafe methods that invalidate, bodies stored in chunks (`ChunkCacheItemNotFoundException` for a lost one), excluded hop-by-hop headers, the deprecation of a null `$maxTtl`. `Freshness` | `CachingHttpClient.php`, `Caching/Freshness.php`, `Exception/ChunkCacheItemNotFoundException.php` | `tests/caching_http_client_test.rs` (all 104 tests, under php-value's mocked clock; `testETagRevalidationWithNativeHttpClient` against the Rust test server) |
| gzip bodies that inflate to much more than they weigh (4 MB of JSON), also on an error response whose exception is thrown when the response is discarded | `Response/TransportResponseTrait.php` | `tests/transport_response_trait_test.rs` (both tests, `native` and `curl` cases; `amp` is n/a) |
| `HttpClientDataCollector` (feature `data-collector`): the traces of the registered `TraceableHttpClient`s, request and error counts in total and per client, the info and options cloned for the profiler, the response content or JSON, retries, a POSIX-shell curl command rebuilt from the `debug` info (resolve, JSON, string and form bodies; none for other bodies or uploads), clients reset after collecting. `ImgStub` is not ported in symfony-var-dumper, so an image body stays `[content]` | `DataCollector/HttpClientDataCollector.php` | `tests/http_client_data_collector_test.rs` (all 13 tests) |
| `ScopingHttpClient`: default options by URL regexp (matched anchored, as `{...}A`), the default regexp for relative URLs, `forBaseUri()`, `withOptions()` | `ScopingHttpClient.php` | `tests/scoping_http_client_test.rs` |
| `HttpClient::create()` and `createForBaseUri()`: a `NativeHttpClient`, as PHP gives without the curl extension and amphp/http-client | `HttpClient.php` | `testCreateClient` is n/a: it asserts a curl or amp client |
| `HttpClientPass`: with `data_collector.http_client` defined, each `http_client.client` service decorated by a `.debug.<id>` `TraceableHttpClient` (priority 100, tagged `kernel.reset`) and registered to the collector; `register_classes()` gives the pass to a container that creates it by class (feature `dependency-injection`) | `DependencyInjection/HttpClientPass.php` | `tests/http_client_pass_test.rs`; `FrameworkBundle`'s compiled test kernel in symfony/framework-bundle's `tests/test_kernel_recorded.rs` |

Differences from PHP, for input that Rust code cannot give or that
php-value does not model (details in `src/http_client_trait.rs`):

- A callable is a `\Closure` object (php-value's `Closure`, or this
  crate's `BodyCallback` for a streamed body); generators, iterators,
  function names and `[object, method]` arrays are not callables here.
- A PHP generator (the response stream of `AsyncResponse`, a chunk
  passthru) is an `internal::generator::Generator`: an `async` body that
  `next()` polls to its next `yield_`, with no async runtime. It runs as
  lazily as PHP's. A passthru that is no generator returns `Ok(None)`.
- `ResponseStream` iterators are `Send`, so that an `AsyncResponse` can keep
  a passthru's generator. `HttpClientInterface::reset()` is
  `ResetInterface::reset()`; it does nothing for a client without one.
- php-value has no user stream wrappers, so `toStream()` and
  `StreamWrapper::createResource()` give a `ResponseResource` (a
  `UserStream` over the `StreamWrapper`), not a `Value::Resource`; its
  methods are PHP's stream functions. `stream_select()` on it
  (`stream_cast()`) is not there. The wrapper's `E_USER_WARNING`s are
  kept for `take_warnings()`.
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
- `$_SERVER` is the process environment, changed only through
  `set_server_var()`.
- `NativeHttpClient` does not support the `ssl` options `passphrase` and
  `ciphers`; `peer_certificate_chain` holds DER strings, not
  `OpenSSLCertificate` objects. As PHP without the curl extension, its
  `debug` info starts with the line that suggests curl.
- `CurlHttpClient`: the `curl` crate has no safe setter inside callbacks
  or for a handle in a multi handle, and the crate forbids `unsafe`. So
  `CURLOPT_FOLLOWLOCATION` stays off and `CurlResponse` follows redirects
  itself (remove the handle, set the new URL, method and headers, add it
  again), as upstream does for its own redirect rules. There is no HTTP/2
  server push (no `CURLMOPT_PUSHFUNCTION`; `testHttp2PushVulcain*` are
  n/a), no share handle (the multi handle shares the DNS cache and
  connections; `share` is a number that `reset()` changes), no
  `CURLOPT_PROTOCOLS` (the scheme is checked before the request and on
  each redirect), no `certinfo` (`peer_certificate_chain` is not filled)
  and `extra.curl` takes only the options the crate has setters for (the
  others give upstream's "is not supported." error). `CURLINFO_HTTPAUTH_AVAIL`
  is read from the `WWW-Authenticate` header. `curl-sys` 0.4.91 builds its
  libcurl without NTLM (it does not define `CURL_ENABLE_NTLM` and
  `HAVE_DES_ECB_ENCRYPT`); the workspace's `.cargo/config.toml` sets them
  in `CFLAGS`. A crate outside this workspace that depends on this one
  gets `auth_ntlm` only with the same `CFLAGS`. `HttpClient::create()` still gives a `NativeHttpClient`.
- A `NativeResponse` that nobody read is still sent and checked when it is
  dropped, as PHP's destructor does, but the error that PHP throws there
  is lost; call `getStatusCode()` or `getHeaders()` to see it.
- The IPv6 tests skip, with a note on stderr, on a machine with no IPv6
  loopback, and `testMaxConnectDuration` skips on a network that answers
  connections to a non-routable address. `testUnixSocket` (Curl) skips when
  the Docker socket is missing or does not answer.
- A PHP generator body is an iterator of `Result` pieces: a throw in the
  generator, or an exception object in the body, is an `Err` piece.
- PHP destructors run when the last reference goes; Rust has no throwing
  destructors, so `do_destruct()` is an explicit call and a stream checks
  each error chunk it gave out.
