<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailchimp-mailer

Port of [symfony/mailchimp-mailer](https://github.com/symfony/mailchimp-mailer)
(pin in `parity/packages.tsv`): the Mandrill (Mailchimp Transactional)
transports and webhook of `php2rs-rustfony-mailer`.

```text
mandrill+api://KEY@default
mandrill+https://KEY@default
mandrill+smtp://USERNAME:PASSWORD@default
```

- `MandrillApiTransport` posts the `Email` as JSON to
  `https://mandrillapp.com/api/1.0/messages/send.json`; tags and metadata
  go into the payload.
- `MandrillHttpTransport` posts the raw message to
  `https://mandrillapp.com/api/1.0/messages/send-raw.json`.
- `MandrillSmtpTransport` is an `EsmtpTransport` to `smtp.mandrillapp.com`.
  The HTTP and SMTP transports add the `X-MC-Tags` and `X-MC-Metadata`
  headers (`MandrillHeadersTrait`).
- `MandrillTransportFactory` creates them from `mandrill`, `mandrill+api`,
  `mandrill+https` and `mandrill+smtp(s)` DSNs.
- `MailchimpRequestParser` (a webhook `AbstractRequestParser`) checks the
  `X-Mandrill-Signature` (HMAC-SHA1 of the URL and the sorted form fields)
  and `MailchimpPayloadConverter` turns each event of `mandrill_events`
  into a `MailerDeliveryEvent` or `MailerEngagementEvent`.
- A `RemoteTemplateEmail` is sent with the template of the provider.
- The `X-MC-ReturnPathDomain` header sets the return path domain.

Tests: `cargo test -p symfony-mailchimp-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
