<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailer-send-mailer

Port of [symfony/mailer-send-mailer](https://github.com/symfony/mailer-send-mailer)
(pin in `parity/packages.tsv`): the MailerSend transports and webhook of
`php2rs-rustfony-mailer`.

```text
mailersend+api://KEY@default
mailersend+smtp://USERNAME:PASSWORD@default[?require_tls=false]
mailersend://USERNAME:PASSWORD@default
```

- `MailerSendApiTransport` posts an `Email` as JSON to
  `https://api.mailersend.com/v1/email` with a `Bearer` token. It takes
  the message id from the `x-message-id` response header, and fails on a
  non-202 answer or an `ALL_SUPPRESSED` warning.
- `MailerSendSmtpTransport` is an `EsmtpTransport` to
  `smtp.mailersend.net:587` with TLS required.
- `MailerSendTransportFactory` creates them from `mailersend`,
  `mailersend+smtp` and `mailersend+api` DSNs.
- `MailerSendRequestParser` (a webhook `AbstractRequestParser`) accepts
  the v1 and v2 payloads, checks the `Signature` HMAC, and answers a
  `webhook.test` ping (signed with `TEST_SECRET`) with a 202 rejection.
  `MailerSendPayloadConverter` turns the payload into a
  `MailerDeliveryEvent` or `MailerEngagementEvent`.
- A `RemoteTemplateEmail` is sent with the template of the provider.
- A `TagHeader` is supported in the API and SMTP transports.

Tests: `cargo test -p symfony-mailer-send-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures_v1.json` and
`webhook_fixtures_v2.json` hold upstream's `Tests/Webhook/v1/Fixtures` and
`v2/Fixtures`, recorded with `scripts/record.sh webhook-fixtures`.
