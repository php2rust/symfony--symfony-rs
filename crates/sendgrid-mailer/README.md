<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-sendgrid-mailer

Port of [symfony/sendgrid-mailer](https://github.com/symfony/sendgrid-mailer)
(pin in `parity/packages.tsv`): the Sendgrid transports and webhook of
`php2rs-rustfony-mailer`.

```text
sendgrid+api://KEY@default[?region=eu]
sendgrid+smtp://KEY@default[?region=eu]
```

- `SendgridApiTransport` posts the `Email` as JSON (bearer key) to
  `https://api[.REGION].sendgrid.com/v3/mail/send`. Tags become
  `categories` (10 at most), metadata `custom_args`, a `Send-At` date
  header `send_at`, and a `SuppressionGroupHeader` the `asm` group.
- `SendgridSmtpTransport` is an `EsmtpTransport` to
  `smtp[.REGION].sendgrid.net:465` (TLS); it turns a suppression group into
  the `X-SMTPAPI` header.
- `SuppressionGroupHeader` is an `UnstructuredHeader` marked with its
  class; its group id and groups to display are read back from its JSON
  value.
- `SendgridTransportFactory` creates them from `sendgrid`, `sendgrid+api`,
  `sendgrid+smtp` and `sendgrid+smtps` DSNs.
- `SendgridRequestParser` (a webhook `AbstractRequestParser`) checks the
  timestamp window (300 s) and the signature when a secret (the base64 DER
  public key) is set, and `SendgridPayloadConverter` turns each event into
  a `MailerDeliveryEvent` or `MailerEngagementEvent`.

`openssl_verify()` is done with the `rsa` (PKCS #1 v1.5) and `p256`
(ECDSA) crates: the key may be RSA or EC P-256 (Sendgrid's own keys), other
key types give `Public key is wrong.` (PLAN.md "Sendgrid's webhook
signatures").
- A `RemoteTemplateEmail` is sent with the template of the provider.
- The request parser takes a clock (`with_clock()`).

Tests: `cargo test -p symfony-sendgrid-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`. The signed
tests sign with upstream's RSA key as `openssl_sign()` does (PKCS #1 v1.5
is deterministic).
