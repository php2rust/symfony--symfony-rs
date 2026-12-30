<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mattermost-notifier

Port of [symfony/mattermost-notifier](https://github.com/symfony/mattermost-notifier)
(pin in `parity/packages.tsv`): the [Mattermost](https://api.mattermost.com)
chat transport of `php2rs-rustfony-notifier`.

```text
mattermost://ACCESS_TOKEN@HOST/PATH?channel=CHANNEL
```

- `MattermostTransport` posts a `ChatMessage` (JSON, bearer token) to
  `https://HOST/PATH/api/v4/posts`; the reply's `id` is the sent message's
  id.
- `MattermostOptions` is the post's extra fields; its `recipient_id` (the
  channel) is not sent as a field.
- `MattermostTransportFactory` creates the transport from a `mattermost`
  DSN.

Tests: `cargo test -p symfony-mattermost-notifier` (a mock HTTP client; no
network).
