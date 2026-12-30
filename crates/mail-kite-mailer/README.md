<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mail-kite-mailer

Port of [symfony/mail-kite-mailer](https://github.com/symfony/mail-kite-mailer)
(pin in `parity/packages.tsv`): the MailKite transports of
`php2rs-rustfony-mailer`.

```text
mailkite+smtp://API_KEY@default
mailkite://API_KEY@default
mailkite+smtps://API_KEY@default
mailkite+api://API_KEY@default
```

- `MailKiteApiTransport` posts an `Email` as JSON to MailKite's send
  endpoint: one reply-to address is its own field, several are a raw
  `Reply-To` header. Inline attachments are refused, because the API has
  no `Content-ID`.
- `MailKiteSmtpTransport` is an `EsmtpTransport` to
  `smtp.mailkite.dev:587` (STARTTLS), or port 465 for `mailkite+smtps`.
- `MailKiteTransportFactory` creates them from `mailkite`,
  `mailkite+smtp`, `mailkite+smtps` and `mailkite+api` DSNs.

Tests: `cargo test -p symfony-mail-kite-mailer` (a mock HTTP client; no
network).
