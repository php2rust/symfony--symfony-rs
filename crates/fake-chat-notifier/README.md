<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-fake-chat-notifier

Port of [symfony/fake-chat-notifier](https://github.com/symfony/fake-chat-notifier)
(pin in `parity/packages.tsv`): the FakeChat transports of
`php2rs-rustfony-notifier`, for development. They do not send a chat message.

```text
fakechat+email://MAILER_TRANSPORT?to=TO&from=FROM
fakechat+logger://default
```

- `FakeChatEmailTransport` sends a `ChatMessage` as an e-mail with a
  `php2rs-rustfony-mailer` `MailerInterface`. A mailer transport other than
  `default` goes into the `X-Transport` header.
- `FakeChatLoggerTransport` writes a `ChatMessage` to a `psr-log` logger
  (level `info`).
- `FakeChatTransportFactory` creates the transports. It needs a mailer for
  `fakechat+email` and a logger for `fakechat+logger`.

Tests: `cargo test -p symfony-fake-chat-notifier` (a dummy mailer and a test
logger; no network).
