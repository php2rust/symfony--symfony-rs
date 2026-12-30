<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-zulip-notifier

Port of [symfony/zulip-notifier](https://github.com/symfony/zulip-notifier)
(pin in `parity/packages.tsv`): the [Zulip](https://zulip.com) chat
transport of `php2rs-rustfony-notifier`.

```text
zulip://EMAIL:TOKEN@HOST?channel=CHANNEL
```

- `ZulipTransport` posts a `ChatMessage` as a form to
  `https://<host>/api/v1/messages`, with basic authentication. A message
  with a recipient (`ZulipOptions`' `recipient`) is a private message to
  that recipient; any other message goes to the channel's stream and needs
  a `topic`, else the transport throws a `LogicException`. A status other
  than 200 is a `TransportException` with the reply's `msg` and `code`;
  the reply's `id` is the sent message's id.
- `ZulipTransportFactory` creates the transport from a `zulip` DSN. The
  email, the token and the `channel` option are required.

Tests: `cargo test -p symfony-zulip-notifier` (a mock HTTP client; no
network).
