# symfony-sweego-mailer

Port of [symfony/sweego-mailer](https://github.com/symfony/sweego-mailer)
(pin in `parity/packages.tsv`): the Sweego transports and webhook of
`php2rs-rustfony-mailer`.

```text
sweego+api://API_KEY@default
sweego+smtp://LOGIN:PASSWORD@HOST:PORT
sweego://LOGIN:PASSWORD@HOST:PORT
```

- `SweegoApiTransport` posts an `Email` as JSON to
  `https://api.sweego.io/send` with the `Api-Key` header (at most 5 custom
  headers).
- `SweegoSmtpTransport` is an `EsmtpTransport` with TLS. Upstream throws a
  `TypeError` for an SMTP DSN without a port; here the port is 0 (the
  default port).
- `SweegoTransportFactory` creates them from `sweego`, `sweego+smtp` and
  `sweego+api` DSNs.
- `SweegoRequestParser` (a webhook `AbstractRequestParser`) checks the
  `webhook-signature` HMAC and the `webhook-timestamp` window (300 s), and
  `SweegoPayloadConverter` turns the payload into a `MailerDeliveryEvent`
  or `MailerEngagementEvent`.
- Cc and Bcc recipients are supported.
- The request parser takes a clock (`with_clock()`).

Tests: `cargo test -p symfony-sweego-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
