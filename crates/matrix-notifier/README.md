<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-matrix-notifier

Port of [symfony/matrix-notifier](https://github.com/symfony/matrix-notifier)
(pin in `parity/packages.tsv`): the [Matrix](https://spec.matrix.org/latest/client-server-api/)
chat transport of `php2rs-rustfony-notifier`.

```text
matrix://HOST:PORT/?accessToken=TOKEN&ssl=true
```

- `MatrixTransport` sends a `ChatMessage` as an `m.room.message` event
  (`PUT /_matrix/client/v3/rooms/ROOM/send/m.room.message/UUID`, the UUID
  from `php2rs-rustfony-uid`). The recipient is a room id (`!`), a room alias
  (`#`, resolved first) or a user (`@`: the direct-message room from the
  account's `m.direct` data, made when missing). With the
  `org.matrix.custom.html` format, `body` is the subject without tags
  (`php2rs-rustfony-mime`'s `strip_tags()`).
- `MatrixOptions` is the event content (`recipient_id`, `msgtype`,
  `format`, ...).
- `MatrixTransportFactory` creates the transport from a `matrix` DSN.

Tests: `cargo test -p symfony-matrix-notifier` (a mock HTTP client; no
network).
