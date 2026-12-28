# symfony-mail-pace-mailer

Port of [symfony/mail-pace-mailer](https://github.com/symfony/mail-pace-mailer)
(pin in `parity/packages.tsv`): the MailPace transports of
`php2rs-rustfony-mailer`.

```text
mailpace+api://KEY@default
mailpace+smtp://KEY@default
mailpace://KEY@default
```

- `MailPaceApiTransport` posts an `Email` as JSON to
  `https://app.mailpace.com/api/v1/send` with the `MailPace-Server-Token`
  header. `TagHeader`s become `tags`; other custom headers go in `Headers`.
- `MailPaceSmtpTransport` is an `EsmtpTransport` to `smtp.mailpace.com:587`
  with TLS required. Before it sends, it turns `TagHeader`s into one
  `X-MailPace-Tags` header.
- `MailPaceTransportFactory` creates them from `mailpace`, `mailpace+api`,
  `mailpace+smtp` and `mailpace+smtps` DSNs.

Tests: `cargo test -p symfony-mail-pace-mailer` (a mock HTTP client; no
network).
