# symfony-brevo-notifier

Port of [symfony/brevo-notifier](https://github.com/symfony/brevo-notifier)
(pin in `parity/packages.tsv`): the [Brevo](https://www.brevo.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
brevo://API_KEY@default?sender=SENDER
```

- `BrevoTransport` posts an `SmsMessage` as JSON (`api-key` header) to
  `https://api.brevo.com/v3/transactionalSMS/send`; options other than
  `BrevoOptions` are refused (`UnsupportedOptionsException`).
- `BrevoOptions` set `webUrl`, `type` and `tag`.
- `BrevoTransportFactory` creates the transport from a `brevo` DSN.

Tests: `cargo test -p symfony-brevo-notifier` (a mock HTTP client; no
network).
