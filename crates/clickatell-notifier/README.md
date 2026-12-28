# symfony-clickatell-notifier

Port of [symfony/clickatell-notifier](https://github.com/symfony/clickatell-notifier)
(pin in `parity/packages.tsv`): the [Clickatell](https://www.clickatell.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
clickatell://ACCESS_TOKEN@default[?from=FROM]
```

- `ClickatellTransport` posts an `SmsMessage` as JSON (bearer token) to
  `https://api.clickatell.com/rest/message`; the message id is the API's
  `apiMessageId`.
- `ClickatellTransportFactory` creates the transport from a `clickatell`
  DSN.

Tests: `cargo test -p symfony-clickatell-notifier` (a mock HTTP client; no
network).
