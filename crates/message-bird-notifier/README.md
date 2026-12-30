<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-message-bird-notifier

Port of [symfony/message-bird-notifier](https://github.com/symfony/message-bird-notifier)
(pin in `parity/packages.tsv`): the [MessageBird](https://developers.messagebird.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
messagebird://TOKEN@default?from=FROM
```

- `MessageBirdTransport` posts an `SmsMessage` as a form (basic auth
  `AccessKey:TOKEN`) to `https://rest.messagebird.com/messages`; the
  reply's `id` is the sent message's id.
- `MessageBirdOptions` is the message's extra API fields.
- `MessageBirdTransportFactory` creates the transport from a `messagebird`
  DSN.

Tests: `cargo test -p symfony-message-bird-notifier` (a mock HTTP client;
no network).
