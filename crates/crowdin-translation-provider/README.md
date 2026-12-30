<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-crowdin-translation-provider

Port of
[symfony/crowdin-translation-provider](https://github.com/symfony/crowdin-translation-provider)
(pin in `parity/packages.tsv`): the [Crowdin](https://crowdin.com)
translation provider of `php2rs-rustfony-translation`.

```text
crowdin://PROJECT_ID:API_TOKEN@default
crowdin://PROJECT_ID:API_TOKEN@ORGANIZATION.default
```

- `CrowdinProvider::write()` lists the project's files, and adds the
  target languages that the project does not have. For each domain of the default locale's catalogue, it uploads the XLIFF content to a
  storage and adds the file `<domain>.xlf`, or updates the file if it
  exists. Then, for each other locale, it uploads the translations and
  imports them, and waits until the import is finished (at most 300
  seconds, one check each second). `read()` asks an export of the
  project translations for each locale and domain (or downloads the
  source file for the default locale; without locales it reads all the
  project's languages, and without domains all its files) and loads the XLIFF content
  (content that is not XLIFF is an `InvalidResourceException`; the
  loader never reads a local file). `delete()` downloads each source
  file, removes the given keys and updates the file.
- `CrowdinProviderFactory` creates the provider from a `crowdin` DSN:
  the user is the project id and the password is the API token. The host
  `default` is `api.crowdin.com`, and `<organization>.default` is
  `<organization>.api.crowdin.com`. Its HTTP client is the given one in
  a `RetryableHttpClient` (upstream's default retry strategy) scoped to
  `https://<host>/api/v2/`. `CrowdinProvider::without_project_id()` is the
  deprecated constructor form, for a client scoped to the project.

Contract notes:

- A `ProviderException` is a thrown `ProviderException` whose properties
  `response` (the response as a PHP object with `getInfo()`,
  `getStatusCode()`, `getHeaders()` and `getContent()`) and `debug` hold
  what `getResponse()` and `getDebug()` give.
- An HTTP client error of the factory (a host that does not resolve to a
  base URI) is an `\InvalidArgumentException` of the translation
  component.

Tests: `cargo test -p symfony-crowdin-translation-provider` (a mock HTTP
client; no network).
