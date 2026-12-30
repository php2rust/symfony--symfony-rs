<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-engagespot-notifier

Port of [symfony/engagespot-notifier](https://github.com/symfony/engagespot-notifier)
(pin in `parity/packages.tsv`): the [Engagespot](https://engagespot.co)
push transport of `php2rs-rustfony-notifier`.

```text
engagespot://API_KEY@default?campaign_name=CAMPAIGN_NAME
```

- `EngagespotTransport` posts a `PushMessage` as JSON (header `API-Key`) to
  `https://api.engagespot.co/2/campaigns`, to the `to` recipient, to the
  `identifiers` list, or to everyone.
- `EngagespotOptions` sets the campaign name, the recipients, the icon and
  the URL.
- `EngagespotTransportFactory` creates the transport from an `engagespot`
  DSN.

Tests: `cargo test -p symfony-engagespot-notifier` (a mock HTTP client; no
network).
