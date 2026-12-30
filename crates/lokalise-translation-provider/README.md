<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-lokalise-translation-provider

Port of
[symfony/lokalise-translation-provider](https://github.com/symfony/lokalise-translation-provider)
(pin in `parity/packages.tsv`): the [Lokalise](https://lokalise.com)
translation provider of `php2rs-rustfony-translation`.

```text
lokalise://PROJECT_ID:API_KEY@default
```

- `LokaliseProvider::write()` creates the languages Lokalise does not
  have yet, gets the ids of the keys that exist for each domain (file
  `<domain>.xliff`), creates the missing keys (500 a request), then puts
  the translations of every catalogue in one request. A translation that
  is the key itself (a message the catalogue does not have) is not sent.
- `read()` exports the files of the given locales and domains as
  `symfony_xliff` (all of them for an empty list). Status 406 (no keys) gives an empty bag. Status 413 (a
  project too big) starts an asynchronous export, waits for its process
  (one check each half second) and downloads the ZIP archive from its URL,
  without the API token. Content that is not XLIFF is an
  `InvalidResourceException` (the loader never reads a local file).
  Lokalise's `-` in language codes becomes `_`.
- `delete()` gets the ids of the catalogue's keys and deletes them in one
  request; it sends nothing when there are none.
- `LokaliseProviderFactory` creates the provider from a `lokalise` DSN:
  the user is the project id and the password is the API key. The host
  `default` is `api.lokalise.com`. Its HTTP client is the given one scoped
  to `https://<host>/api2/projects/<project id>/` with the `X-Api-Token`
  header.

Contract notes:

- The asynchronous export reads the archive in memory with the
  [zip](https://docs.rs/zip) crate, where upstream extracts it to a
  temporary directory. The languages and files come in the sorted order of
  upstream's `scandir()`. An archive that does not open is the
  `\ValueError` "Invalid or uninitialized Zip object" that
  `ZipArchive::extractTo()` throws for it; an entry that does not
  decompress is upstream's "Failed to unzip" `RuntimeException`. The
  `zip` extension is always there, so its missing-extension error does not
  occur.
- A `ProviderException` is a thrown `ProviderException` whose properties
  `response` (the response as a PHP object with `getInfo()`,
  `getStatusCode()`, `getHeaders()` and `getContent()`) and `debug` hold
  what `getResponse()` and `getDebug()` give.
- An HTTP client error of the factory (a host that does not resolve to a
  base URI) is an `\InvalidArgumentException` of the translation
  component.

Tests: `cargo test -p symfony-lokalise-translation-provider` (a mock HTTP
client; no network). The `Symfony-locale.zip` fixture is built by the
tests from its two XLIFF entries.
