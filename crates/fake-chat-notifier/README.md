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
