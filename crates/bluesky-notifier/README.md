<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-bluesky-notifier

Port of [symfony/bluesky-notifier](https://github.com/symfony/bluesky-notifier)
(pin in `parity/packages.tsv`): the [Bluesky](https://bsky.app) chat
transport of `php2rs-rustfony-notifier`.

```text
bluesky://USER:PASSWORD@bsky.social
```

- `BlueskyTransport` creates a session at the first send
  (`com.atproto.server.createSession`), then posts a `ChatMessage` as an
  `app.bsky.feed.post` record (`com.atproto.repo.createRecord`) with the
  clock's time in UTC. Mentions (`@handle`, resolved with
  `com.atproto.identity.resolveHandle`), links and hashtags become facets with byte
  offsets. `BlueskyOptions::attach_media()` uploads images and
  `attach_card()` a website card's thumbnail (`com.atproto.repo.uploadBlob`).
  The record's `uri` is the sent message's id and its `cid` is in the
  sent message's info.
- `BlueskyTransportFactory` creates the transport from a `bluesky` DSN,
  with an optional logger and clock. The user and the password are
  required.

Tests: `cargo test -p symfony-bluesky-notifier` (a mock HTTP client and a
mock clock; no network).
