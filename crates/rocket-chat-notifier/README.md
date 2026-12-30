<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-rocket-chat-notifier

Port of [symfony/rocket-chat-notifier](https://github.com/symfony/rocket-chat-notifier)
(pin in `parity/packages.tsv`): the [Rocket.Chat](https://rocket.chat)
chat transport of `php2rs-rustfony-notifier`.

```text
rocketchat://ACCESS_TOKEN@default?channel=CHANNEL
```

- `RocketChatTransport` posts a `ChatMessage` as JSON to the incoming
  webhook `https://rocketchat.com/hooks/ACCESS_TOKEN`; the reply's
  `message._id` is the sent message's id. Its errors never hold the
  webhook URL, so the token does not leak.
- `RocketChatOptions` holds the attachments, payload and channel.
- `RocketChatTransportFactory` creates the transport from a `rocketchat`
  DSN.

Tests: `cargo test -p symfony-rocket-chat-notifier` (a mock HTTP client;
no network).
