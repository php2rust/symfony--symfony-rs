# symfony-esendex-notifier

Port of [symfony/esendex-notifier](https://github.com/symfony/esendex-notifier)
(pin in `parity/packages.tsv`): the [Esendex](https://www.esendex.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
esendex://EMAIL:PASSWORD@default?accountreference=ACCOUNT_REFERENCE&from=FROM
```

- `EsendexTransport` posts an `SmsMessage` as JSON (basic auth) to
  `https://api.esendex.com/v1.0/messagedispatcher`; the message id is the
  first message header's `id`.
- `EsendexOptions` sets the account reference.
- `EsendexTransportFactory` creates the transport from an `esendex` DSN.

Tests: `cargo test -p symfony-esendex-notifier` (a mock HTTP client; no
network).
