<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-zoho-cpaas-mailer

Port of [symfony/zoho-cpaas-mailer](https://github.com/symfony/zoho-cpaas-mailer)
(pin in `parity/packages.tsv`): the Zoho CPaaS (formerly ZeptoMail)
transports of `php2rs-rustfony-mailer`.

```text
zohocpaas+api://API_KEY@default
zohocpaas://API_KEY@default
zohocpaas+api://API_KEY@cpaas.zoho.eu
zohocpaas+smtp://USERNAME:PASSWORD@default
zohocpaas+smtps://USERNAME:PASSWORD@smtp.zeptomail.eu
```

- `ZohoCpaasApiTransport` posts an `Email` as JSON to `cpaas.zoho.com`,
  or to the DSN's host (the account's data centre), with attachments,
  inline images, custom headers and the tracking settings.
- `ZohoCpaasSmtpTransport` is an `EsmtpTransport` to
  `smtp.zeptomail.com`: port 587 with STARTTLS, or port 465 with TLS from
  the start for `zohocpaas+smtps`. A `TrackingHeader` becomes the
  `X-TM-OPEN-TRACK` and `X-TM-CLICK-TRACK` headers.
- `ZohoCpaasTransportFactory` creates them from `zohocpaas`,
  `zohocpaas+api`, `zohocpaas+smtp` and `zohocpaas+smtps` DSNs.

Tests: `cargo test -p symfony-zoho-cpaas-mailer` (a mock HTTP client; no
network).
