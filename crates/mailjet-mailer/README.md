<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailjet-mailer

Port of [symfony/mailjet-mailer](https://github.com/symfony/mailjet-mailer)
(pin in `parity/packages.tsv`): the Mailjet transports and webhook of
`php2rs-rustfony-mailer`.

```text
mailjet+api://ACCESS_KEY:SECRET_KEY@default[?sandbox=true]
mailjet+smtp://ACCESS_KEY:SECRET_KEY@default[?require_tls=false]
```

- `MailjetApiTransport` posts the `Email` fields as JSON to
  `https://api.mailjet.com/v3.1/send` (Basic auth). The `X-MJ-*` and
  `X-Mailjet-*` headers of `HEADER_TO_MESSAGE` become message fields
  (cast to bool, int, JSON or string); the other headers, except the
  forbidden ones, go to `Headers`.
- `MailjetSmtpTransport` is an `EsmtpTransport` to `in-v3.mailjet.com:587`
  with TLS required.
- `MailjetTransportFactory` creates them from `mailjet`, `mailjet+api`,
  `mailjet+smtp` and `mailjet+smtps` DSNs.
- `MailjetRequestParser` (a webhook `AbstractRequestParser`) checks the
  optional Basic credentials, and `MailjetPayloadConverter` turns the
  event into a `MailerDeliveryEvent` or `MailerEngagementEvent`.

The compat `filter_var()` does not port `FILTER_VALIDATE_EMAIL`, so the
`X-MJ-TemplateErrorReporting` check uses PHP 8.4's pattern from
`ext/filter` (with its 320-byte limit) through `php-pcre`.
- A `RemoteTemplateEmail` is sent with the template of the provider.
- The `X-MJ-TemplateID` header is deprecated.

Tests: `cargo test -p symfony-mailjet-mailer` (a mock HTTP client; no
network). `tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
