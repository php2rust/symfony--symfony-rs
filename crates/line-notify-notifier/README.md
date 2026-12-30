<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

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
