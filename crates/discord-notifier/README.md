<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-discord-notifier

Port of [symfony/discord-notifier](https://github.com/symfony/discord-notifier)
(pin in `parity/packages.tsv`): the [Discord](https://discord.com) webhook
and bot chat transports of `php2rs-rustfony-notifier`.

```text
discord://TOKEN@default?webhook_id=ID
discord+bot://BOT_TOKEN@default
```

- `DiscordTransport` posts a `ChatMessage` as JSON to
  `https://discord.com/api/webhooks/ID/TOKEN`. Its errors do not carry the
  HTTP client's error (the URL holds the token).
- `DiscordBotTransport` posts a `ChatMessage` with `DiscordOptions` and a
  recipient (the channel id, one URL path segment) to
  `https://discord.com/api/channels/CHANNEL/messages` (`Bot` token).
- `DiscordOptions` set `username`, `avatar_url`, `tts` and up to 10
  embeds; `embeds` has `DiscordEmbed` and its author, field, footer and
  media objects.
- `DiscordTransportFactory` creates them from `discord` and `discord+bot`
  DSNs.

Tests: `cargo test -p symfony-discord-notifier` (a mock HTTP client; no
network).
