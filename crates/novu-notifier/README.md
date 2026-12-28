# symfony-novu-notifier

Port of [symfony/novu-notifier](https://github.com/symfony/novu-notifier)
(pin in `parity/packages.tsv`): the [Novu](https://novu.co) push transport
of `php2rs-rustfony-notifier`.

```text
novu://API_KEY@default
```

- `NovuTransport` posts a `PushMessage` as an event trigger (header
  `Authorization: ApiKey API_KEY`) to
  `https://web.novu.co/v1/events/trigger`; the message content is the
  event payload (JSON) and the options' subscriber is the recipient.
- `NovuOptions` holds the subscriber's fields, the overrides and the
  context (`with_context()`).
- `NovuSubscriberRecipient` is a recipient with a Novu subscriber id. Its
  overrides are deprecated: give them to `NovuOptions`.
- `NovuTransportFactory` creates the transport from a `novu` DSN.

Tests: `cargo test -p symfony-novu-notifier` (a mock HTTP client; no
network).
