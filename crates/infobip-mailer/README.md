<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-infobip-mailer

Port of [symfony/infobip-mailer](https://github.com/symfony/infobip-mailer)
(pin in `parity/packages.tsv`): the Infobip transports of
`php2rs-rustfony-mailer`.

```text
infobip+api://KEY@BASE_URL
infobip+smtp://KEY@default[?require_tls=false]
```

- `InfobipApiTransport` posts an `Email` as `multipart/form-data` to
  `https://BASE_URL/email/3/send` (the `X-Infobip-*` headers become form
  fields; inline images are referenced by file name). The form body is
  sent as one string, where upstream gives the HTTP client an iterator.
- `InfobipSmtpTransport` is an `EsmtpTransport` to
  `smtp-api.infobip.com:587` with TLS required.
- `InfobipTransportFactory` creates them from `infobip`, `infobip+api`,
  `infobip+smtp` and `infobip+smtps` DSNs.
- A `TrackingHeader` becomes the provider's tracking settings.

Tests: `cargo test -p symfony-infobip-mailer` (a mock HTTP client; no
network).
