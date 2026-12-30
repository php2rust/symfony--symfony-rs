<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailgun-mailer

Port of [symfony/mailgun-mailer](https://github.com/symfony/mailgun-mailer)
(pin in `parity/packages.tsv`): the Mailgun transports and webhook of
`php2rs-rustfony-mailer`.

```text
mailgun+api://KEY:DOMAIN@default[?region=eu]
mailgun+https://KEY:DOMAIN@default[?region=eu]
mailgun+smtp://USERNAME:PASSWORD@default[?region=eu&require_tls=false]
```

- `MailgunApiTransport` posts the `Email` fields as a `multipart/form-data`
  body to `https://api[.REGION].mailgun.net/v3/DOMAIN/messages`. The tags
  become `o:tag` fields and the metadata `v:` fields; inline parts are
  renamed to a plain file name and the HTML's `cid:` references follow.
- `MailgunHttpTransport` posts the whole MIME message to
  `.../messages.mime`.
- `MailgunSmtpTransport` is an `EsmtpTransport` to
  `smtp[.REGION].mailgun.org:587` with TLS required.
- The HTTP and SMTP transports turn the tag and metadata headers into
  `X-Mailgun-Tag` and `X-Mailgun-Variables` (`add_mailgun_headers`, the
  `MailgunHeadersTrait`).
- `MailgunTransportFactory` creates them from `mailgun`, `mailgun+api`,
  `mailgun+https`, `mailgun+smtp` and `mailgun+smtps` DSNs.
- `MailgunRequestParser` (a webhook `AbstractRequestParser`) checks the
  timestamp window (300 s) and the signature HMAC, and
  `MailgunPayloadConverter` turns the `event-data` into a
  `MailerDeliveryEvent` or `MailerEngagementEvent`.

The form body is sent as one string, not as upstream's iterable.
- A `RemoteTemplateEmail` is sent with the template of the provider.
- The `template` header is deprecated.
- The request parser takes a clock (`with_clock()`).

Tests: `cargo test -p symfony-mailgun-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
