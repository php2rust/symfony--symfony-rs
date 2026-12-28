# symfony-line-bot-notifier

Port of [symfony/line-bot-notifier](https://github.com/symfony/line-bot-notifier)
(pin in `parity/packages.tsv`): the [LINE](https://developers.line.biz/en/docs/messaging-api/)
bot chat transport of `php2rs-rustfony-notifier`.

```text
linebot://ACCESS_TOKEN@default?receiver=RECEIVER
```

- `LineBotTransport` sends a `ChatMessage` as a text message to the
  receiver: a JSON POST with a bearer token to
  `https://api.line.me/v2/bot/message/push`.
- `LineBotOptions` sets the receiver of one message.
- `LineBotTransportFactory` creates the transport from a `linebot` DSN; the
  `receiver` option must be a string.

Tests: `cargo test -p symfony-line-bot-notifier` (a mock HTTP client; no
network).
