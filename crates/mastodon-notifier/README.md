<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mastodon-notifier

Port of [symfony/mastodon-notifier](https://github.com/symfony/mastodon-notifier)
(pin in `parity/packages.tsv`): the [Mastodon](https://docs.joinmastodon.org/methods/statuses/)
chat transport of `php2rs-rustfony-notifier`.

```text
mastodon://ACCESS_TOKEN@HOST
```

- `MastodonTransport` posts a `ChatMessage` as a status (JSON, bearer
  token) to `https://HOST/api/v1/statuses`; the reply's `id` is the sent
  message's id. Media files are first posted as `multipart/form-data`
  (`php2rs-rustfony-mime`) to `/api/v2/media`.
- `MastodonOptions` sets a poll and media attachments. The attachments hold
  `File` objects, so they are kept beside the options array and
  `to_array()` leaves them out.
- `MastodonTransportFactory` creates the transport from a `mastodon` DSN
  (the DSN's host is the instance).

Tests: `cargo test -p symfony-mastodon-notifier` (a mock HTTP client; no
network). The upstream GIF fixture is a base64 constant in the test,
written to a temporary file.
