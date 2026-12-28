# symfony-line-notify-notifier

Port of [symfony/line-notify-notifier](https://github.com/symfony/line-notify-notifier)
(pin in `parity/packages.tsv`): the [LINE Notify](https://notify-bot.line.me/doc/en/)
chat transport of `php2rs-rustfony-notifier`.

Deprecated since Symfony 8.2: LINE Notify was shut down. Use
`php2rs-rustfony-line-bot-notifier`.

```text
linenotify://TOKEN@default
```

- `LineNotifyTransport` posts a `ChatMessage` with a bearer token to
  `https://notify-api.line.me/api/notify`.
- `LineNotifyTransportFactory` creates the transport from a `linenotify`
  DSN.

Tests: `cargo test -p symfony-line-notify-notifier` (a mock HTTP client; no
network).
