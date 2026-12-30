<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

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
