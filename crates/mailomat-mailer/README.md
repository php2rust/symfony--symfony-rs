<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailomat-mailer

Port of [symfony/mailomat-mailer](https://github.com/symfony/mailomat-mailer)
(pin in `parity/packages.tsv`): the Mailomat transports and webhook of
`php2rs-rustfony-mailer`.

```text
mailomat+api://KEY@default
mailomat+smtp://USERNAME:PASSWORD@default[?require_tls=false]
mailomat://USERNAME:PASSWORD@default
```

- `MailomatApiTransport` posts an `Email` as JSON to
  `https://api.mailomat.swiss/message` with a `Bearer` token; a non-202
  answer lists the API's violations.
- `MailomatSmtpTransport` is an `EsmtpTransport` to
  `smtp.mailomat.cloud:587` with TLS required. Upstream throws a
  `TypeError` for an SMTP DSN without a user or password; here they are
  empty.
- `MailomatTransportFactory` creates them from `mailomat`, `mailomat+api`,
  `mailomat+smtp` and `mailomat+smtps` DSNs.
- `MailomatRequestParser` (a webhook `AbstractRequestParser`) checks the
  `X-MOM-Webhook-Signature` HMAC and the timestamp window (43200 s by
  default, 0 turns it off), and `MailomatPayloadConverter` turns the
  payload into a `MailerDeliveryEvent` or `MailerEngagementEvent`.
- The request parser takes a clock (`with_clock()`).

Tests: `cargo test -p symfony-mailomat-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
