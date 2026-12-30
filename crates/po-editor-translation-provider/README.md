<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-po-editor-translation-provider

Port of
[symfony/po-editor-translation-provider](https://github.com/symfony/po-editor-translation-provider)
(pin in `parity/packages.tsv`): the [POEditor](https://poeditor.com)
translation provider of `php2rs-rustfony-translation`.

```text
poeditor://PROJECT_ID:API_KEY@default
```

- `PoEditorProvider::write()` adds the languages that the project does not
  have yet, adds the terms of the default locale's catalogue (the domain is
  the term's context and its tag), then sends the translations of each
  catalogue in one request.
- `read()` exports one XLIFF file for each locale and domain, then
  downloads the files. Without domains it reads the tags of the project's
  terms, and without locales the project's languages. Content that is not
  XLIFF is an `InvalidResourceException` (the loader never reads a local
  file).
- `delete()` deletes the terms of all the catalogues in one request.
- POEditor writes `pt-br` for `pt_BR`, but `zh-Hans` for `zh_Hans`: the
  codes of the project's own list are used, and small letters for a
  language that is not in it.
- `PoEditorHttpClient` puts the API key and the project id in the body of
  each `POST` request to the API's base URI.
- `PoEditorProviderFactory` creates the provider from a `poeditor` DSN: the
  user is the project id and the password is the API key. The host
  `default` is `api.poeditor.com`.

Contract notes:

- A `ProviderException` is a thrown `ProviderException` whose properties
  `response` (the response as a PHP object with `getInfo()`,
  `getStatusCode()`, `getHeaders()` and `getContent()`) and `debug` hold
  what `getResponse()` and `getDebug()` give.
- An HTTP client error of the factory (a host that does not resolve to a
  base URI) is an `\InvalidArgumentException` of the translation
  component.

Tests: `cargo test -p symfony-po-editor-translation-provider` (a mock HTTP
client; no network).
