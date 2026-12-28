# symfony-primotexto-notifier

Port of [symfony/primotexto-notifier](https://github.com/symfony/primotexto-notifier)
(pin in `parity/packages.tsv`): the [Primotexto](https://www.primotexto.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
primotexto://API_KEY@default?from=FROM
```

- `PrimotextoTransport` posts an `SmsMessage` as JSON (header
  `X-Primotexto-ApiKey`) to
  `https://api.primotexto.com/v2/notification/messages/send`; the reply's
  `snapshotId` is the sent message's id, and an error `code` is named by
  `PrimotextoErrorCode`.
- `PrimotextoOptions` holds the campaign name, category and date.
- `PrimotextoTransportFactory` creates the transport from a `primotexto`
  DSN.

Tests: `cargo test -p symfony-primotexto-notifier` (upstream has factory
and options tests only).
