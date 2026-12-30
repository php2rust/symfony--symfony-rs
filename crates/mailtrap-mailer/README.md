<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailtrap-mailer

Port of [symfony/mailtrap-mailer](https://github.com/symfony/mailtrap-mailer)
(pin in `parity/packages.tsv`): the Mailtrap transports and webhook of
`php2rs-rustfony-mailer`.

```text
mailtrap+api://TOKEN@default
mailtrap+sandbox://TOKEN@default?inboxId=INBOX_ID
mailtrap+smtp://PASSWORD@default[?require_tls=false]
```

- `MailtrapApiTransport` posts the `Email` fields as JSON (bearer token)
  to `https://send.api.mailtrap.io/api/send`, or to
  `https://sandbox.api.mailtrap.io/api/send/INBOX_ID` with an inbox id.
  The tag becomes `category` (one at most) and the metadata
  `custom_variables`.
- `MailtrapSmtpTransport` is an `EsmtpTransport` to
  `live.smtp.mailtrap.io:587` with TLS required; it turns the tag and
  metadata headers into `X-MT-Category` and `X-MT-Custom-Variables`.
- `MailtrapTransportFactory` creates them from `mailtrap`, `mailtrap+api`,
  `mailtrap+sandbox`, `mailtrap+smtp` and `mailtrap+smtps` DSNs.
- `MailtrapRequestParser` (a webhook `AbstractRequestParser`) checks the
  `Mailtrap-Signature` HMAC, and `MailtrapPayloadConverter` turns each of
  the `events` into a `MailerDeliveryEvent` or `MailerEngagementEvent`.
- A `RemoteTemplateEmail` is sent with the template of the provider.

Tests: `cargo test -p symfony-mailtrap-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
