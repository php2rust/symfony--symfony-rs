<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-resend-mailer

Port of [symfony/resend-mailer](https://github.com/symfony/resend-mailer)
(pin in `parity/packages.tsv`): the Resend transports and webhook of
`php2rs-rustfony-mailer`.

```text
resend+api://API_KEY@default
resend+smtp://resend:API_KEY@default
resend://resend:API_KEY@default
```

- `ResendApiTransport` posts an `Email` as JSON to
  `https://api.resend.com/emails` with a `Bearer` token (at most 50
  addresses a field; `MetadataHeader`s become `tags`, other custom headers
  go in `headers`, unfolded).
- `ResendSmtpTransport` is an `EsmtpTransport` to `smtp.resend.com:465`
  with TLS, user `resend`.
- `ResendTransportFactory` creates them from `resend`, `resend+smtp` and
  `resend+api` DSNs.
- `ResendRequestParser` (a webhook `AbstractRequestParser`) checks the
  Svix `v1` signatures (`svix-signature`, a `whsec_` secret) and the
  `svix-timestamp` window (300 s), and `ResendPayloadConverter` turns the
  payload into a `MailerDeliveryEvent` (with the drop reason) or
  `MailerEngagementEvent`.
- A `RemoteTemplateEmail` is sent with the template of the provider.
- The request parser takes a clock (`with_clock()`).

Tests: `cargo test -p symfony-resend-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
