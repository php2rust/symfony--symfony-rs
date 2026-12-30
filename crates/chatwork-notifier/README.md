<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-chatwork-notifier

Port of [symfony/chatwork-notifier](https://github.com/symfony/chatwork-notifier)
(pin in `parity/packages.tsv`): the [Chatwork](https://www.chatwork.com)
chat transport of `php2rs-rustfony-notifier`.

```text
chatwork://API_TOKEN@default?room_id=ROOM_ID
```

- `ChatworkTransport` posts a `ChatMessage` as a form
  (`X-ChatWorkToken` header) to
  `https://api.chatwork.com/v2/rooms/ROOM_ID/messages`.
- `ChatworkMessageBodyBuilder` writes the body: one `[To:ID]` line per
  user, then the subject, and `self_unread`.
- `ChatworkOptions` set `to` and `selfUnread`.
- `ChatworkTransportFactory` creates the transport from a `chatwork` DSN.

Tests: `cargo test -p symfony-chatwork-notifier` (a mock HTTP client; no
network).
