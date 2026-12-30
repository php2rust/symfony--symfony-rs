<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-turbo-smtp-mailer

Port of [symfony/turbo-smtp-mailer](https://github.com/symfony/turbo-smtp-mailer)
(pin in `parity/packages.tsv`): the TurboSMTP transports and webhook of
`php2rs-rustfony-mailer`.

```text
turbosmtp+smtp://KEY:SECRET@default
turbosmtp+smtp://KEY:SECRET@pro.eu.turbo-smtp.com
turbosmtp+api://KEY:SECRET@default
turbosmtp+api://KEY:SECRET@api.eu.turbo-smtp.com
```

- `TurboSmtpApiTransport` posts an `Email` as JSON to
  `api.turbo-smtp.com`, or to the DSN's host (the EU region).
- `TurboSmtpSmtpTransport` is an `EsmtpTransport` to
  `pro.turbo-smtp.com`, or to the DSN's host.
- `TurboSmtpTransportFactory` creates them from `turbosmtp`,
  `turbosmtp+api` and `turbosmtp+smtp` DSNs.
- `TurboSmtpRequestParser` checks the HTTP Basic credentials against the
  webhook secret (`USERNAME:PASSWORD`) when there is one, and
  `TurboSmtpPayloadConverter` turns the payload into a
  `MailerDeliveryEvent` or a `MailerEngagementEvent`.

Tests: `cargo test -p symfony-turbo-smtp-mailer` (a mock HTTP client; no
network).
`tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
