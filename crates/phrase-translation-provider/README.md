# symfony-phrase-translation-provider

Port of
[symfony/phrase-translation-provider](https://github.com/symfony/phrase-translation-provider)
(pin in `parity/packages.tsv`): the [Phrase](https://phrase.com)
translation provider of `symfony-translation`.

```text
phrase://PROJECT_ID:API_TOKEN@default?userAgent=myProject
```

- `PhraseProvider::write()` uploads each domain of each catalogue as an
  XLIFF file (`<date>-<domain>-<locale>.xlf`) with the `write` options of
  the DSN. A locale Phrase does not have yet is created first.
- `read()` downloads each locale and domain as `symfony_xliff` with the
  `read` options of the DSN. The content is kept in a PSR-6 cache item
  whose key is the SHA-1 of the sorted options; the `ETag` of the answer
  goes back as `If-None-Match`, and a `304` answer uses the cached
  content. A locale can have a fallback locale (read
  option `fallback_locale_enabled`); then the cache is not written. Content that
  is not XLIFF is an `InvalidResourceException`: the loader never reads a
  local file.
- `delete()` deletes the keys of all domains of the bag in one request,
  with a Phrase `name:` search query (`\s`, `:` and `,` escaped).
- Phrase locales are found by code or by name, with `_` or `-`. The list
  is read once, page by page (`Pagination` header).
- `PhraseProviderFactory` creates the provider from a `phrase` DSN: the
  user is the project id, the password is the API token and the
  `userAgent` option is required. The host `default` is `api.phrase.com`.
  Its HTTP client is the given one with the base URI
  `https://<host>/v2/projects/<project id>/` and the `Authorization` and
  `User-Agent` headers.

Contract notes:

- The provider is generic over the PSR-6 pool (`psr_cache`
  `CacheItemPoolInterface`); a cache error that is not a thrown PHP
  exception is psr/cache's `InvalidArgumentException`.
- The factory calls `withOptions()` on an injected client. It takes the
  client as `Arc<dyn ConfigurableClient>` (symfony-http-client
  `shared::ConfigurableClient`), which every sized client implements.
- A `ProviderException` is a thrown `ProviderException` whose properties
  `response` (the response as a PHP object with `getInfo()`,
  `getStatusCode()`, `getHeaders()` and `getContent()`) and `debug` hold
  what `getResponse()` and `getDebug()` give.
- The pin is the split repository's `8.1` branch head, not its latest tag
  (v8.1.7): only the branch has the fix that stops `read()` from loading
  local files (monorepo v8.1.15, same tree).

Tests: `cargo test -p symfony-phrase-translation-provider` (a mock HTTP
client and mocked cache pool; no network).
