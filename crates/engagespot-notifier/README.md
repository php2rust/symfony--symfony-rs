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
