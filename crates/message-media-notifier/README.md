<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-message-media-notifier

Port of [symfony/message-media-notifier](https://github.com/symfony/message-media-notifier)
(pin in `parity/packages.tsv`): the [MessageMedia](https://messagemedia.github.io/documentation/)
SMS transport of `php2rs-rustfony-notifier`.

```text
messagemedia://API_KEY:API_SECRET@default?from=FROM
```

- `MessageMediaTransport` posts an `SmsMessage` as JSON (basic auth
  `API_KEY:API_SECRET`) to `https://api.messagemedia.com/v1/messages`; on
  `202` the reply's `messages[0].message_id` is the sent message's id.
- `MessageMediaOptions` is the message's extra API fields.
- `MessageMediaTransportFactory` creates the transport from a
  `messagemedia` DSN.

Tests: `cargo test -p symfony-message-media-notifier` (a mock HTTP client;
no network).
