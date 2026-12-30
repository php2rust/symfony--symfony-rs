<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-loco-translation-provider

Port of
[symfony/loco-translation-provider](https://github.com/symfony/loco-translation-provider)
(pin in `parity/packages.tsv`): the [Loco](https://localise.biz)
translation provider of `php2rs-rustfony-translation`.

```text
loco://API_KEY@default
loco://API_KEY@default?status=translated,provisional
```

- `LocoProvider::write()` creates the locales that Loco does not have,
  then imports one XLIFF file for each locale and domain; an asset is
  `<domain>__<key>`, tagged with its domain. `read()` asks `export/locale/<locale>.xlf`
  for each locale and domain (`*` for all domains), with the
  `If-Modified-Since` of the translator bag's catalogue when the provider
  has a bag: a 304 keeps the bag's messages, a 404 skips the locale, and
  content that is not XLIFF is an `InvalidResourceException` (the loader
  never reads a local file). `delete()` deletes each key's asset. An HTTP
  status of 500 or more is a `ProviderException` with the response;
  lower failures are logged.
- `LocoProviderFactory` creates the provider from a `loco` DSN: the user is
  the API key, the host `default` is `localise.biz`, and the `status`
  option restricts what `read()` exports. Its HTTP client is the given
  one in a `RetryableHttpClient` (three retries) scoped to
  `https://<host>/api/`.
- `LocoProvider::with_default_locale()` and
  `LocoProviderFactory::with_default_locale()` are the deprecated
  constructor forms with a default locale.

Contract notes:

- A `ProviderException` is a thrown `ProviderException` whose properties
  `response` (the response as a PHP object with `getInfo()`,
  `getStatusCode()`, `getHeaders()` and `getContent()`) and `debug` hold
  what `getResponse()` and `getDebug()` give.
- An HTTP client error of the factory (a host that does not resolve to a
  base URI) is an `\InvalidArgumentException` of the translation
  component.

Tests: `cargo test -p symfony-loco-translation-provider` (a mock HTTP
client; no network).
