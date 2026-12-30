<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-brevo-mailer

Port of [symfony/brevo-mailer](https://github.com/symfony/brevo-mailer)
(pin in `parity/packages.tsv`): the Brevo transports and webhook of
`php2rs-rustfony-mailer`.

```text
brevo+api://KEY@default
brevo+smtp://USERNAME:PASSWORD@default
brevo://USERNAME:PASSWORD@default
```

- `BrevoApiTransport` posts an `Email` as JSON to
  `https://api.brevo.com/v3/smtp/email` with the `api-key` header.
  `TagHeader`s become `tags`, `MetadataHeader`s `X-Mailin-*` headers, and
  the `templateId` and `params` headers top-level fields.
- `BrevoSmtpTransport` is an `EsmtpTransport` to
  `smtp-relay.brevo.com:465` with TLS.
- `BrevoTransportFactory` creates them from `brevo`, `brevo+smtp` and
  `brevo+api` DSNs.
- `BrevoRequestParser` (a webhook `AbstractRequestParser`) accepts requests
  from Brevo's IP ranges (or the ones given) with the `Basic` credentials
  of the secret, and `BrevoPayloadConverter` turns the payload into a
  `MailerDeliveryEvent` or `MailerEngagementEvent`.
- A `RemoteTemplateEmail` is sent with the template of the provider.
- The SMTP port comes from the DSN. The `templateid` and `params` headers
  are deprecated.

Tests: `cargo test -p symfony-brevo-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
