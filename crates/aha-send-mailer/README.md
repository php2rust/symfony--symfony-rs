# symfony-aha-send-mailer

Port of [symfony/aha-send-mailer](https://github.com/symfony/aha-send-mailer)
(pin in `parity/packages.tsv`): the AhaSend transports and webhook of
`symfony-mailer`.

```text
ahasend+api://API_KEY@default
ahasend+smtp://USERNAME:PASSWORD@default
```

- `AhaSendApiTransport` posts the `Email` as JSON (`X-Api-Key` header) to
  `https://api.ahasend.com/v1/email/send`. Tags go into the payload's
  `AhaSend-Tags` header.
- `AhaSendSmtpTransport` is an `EsmtpTransport` to `send.ahasend.com`; it
  reads the message id from the server's answer
  (`EsmtpTransport::with_message_id_parser`).
- `AhaSendTransportFactory` creates them from `ahasend`, `ahasend+api` and
  `ahasend+smtp` DSNs.
- `AhaSendRequestParser` (a webhook `AbstractRequestParser`) checks the
  `webhook-id`, `webhook-timestamp` (300 s window) and `webhook-signature`
  (HMAC-SHA256) headers, and `AhaSendPayloadConverter` turns the event into
  an `AhaSendDeliveryEvent` or a `MailerEngagementEvent`.

Tests: `cargo test -p symfony-aha-send-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
