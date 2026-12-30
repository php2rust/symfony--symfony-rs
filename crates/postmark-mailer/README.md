<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-postmark-mailer

Port of [symfony/postmark-mailer](https://github.com/symfony/postmark-mailer)
(pin in `parity/packages.tsv`): the Postmark transports and webhook of
`php2rs-rustfony-mailer`.

```text
postmark+api://KEY@default[?message_stream=STREAM]
postmark+smtp://ID@default[?require_tls=false&message_stream=STREAM]
postmark://ID@default
```

- `PostmarkApiTransport` posts an `Email` as JSON to
  `https://api.postmarkapp.com/email` with the `X-Postmark-Server-Token`
  header. The `TagHeader` (one only), `MetadataHeader`s and
  `MessageStreamHeader` become the `Tag`, `Metadata` and `MessageStream`
  fields. An "inactive recipient" error (code 406) is dispatched as a
  `PostmarkDeliveryEvent` when the transport has a dispatcher.
- `PostmarkSmtpTransport` is an `EsmtpTransport` to
  `smtp.postmarkapp.com:587` with TLS required; it turns the tag and
  metadata headers into `X-PM-*` headers.
- `PostmarkTransportFactory` creates them from `postmark`, `postmark+api`,
  `postmark+smtp` and `postmark+smtps` DSNs.
- `PostmarkRequestParser` (a webhook `AbstractRequestParser`) accepts
  requests from Postmark's IPs (or the IPs you give), checks the Basic
  credentials when a secret is set, and `PostmarkPayloadConverter` turns
  the payload into a `MailerDeliveryEvent` or `MailerEngagementEvent`.
  The php-date port refuses the `?` format character, so the converter
  reads 7-digit microseconds (`Y-m-d\TH:i:s.u?P`) by hand.
- A `RemoteTemplateEmail` is sent with the template of the provider.

Tests: `cargo test -p symfony-postmark-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
