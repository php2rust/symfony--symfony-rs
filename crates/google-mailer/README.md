# symfony-google-mailer

Port of [symfony/google-mailer](https://github.com/symfony/google-mailer)
(pin in `parity/packages.tsv`): the Gmail transport of `symfony-mailer`.

```text
gmail+smtp://USERNAME:APP_PASSWORD@default
```

- `GmailSmtpTransport` is an `EsmtpTransport` to `smtp.gmail.com:465`.
- `GmailTransportFactory` creates it from `gmail`, `gmail+smtp` and
  `gmail+smtps` DSNs.

Tests: `cargo test -p symfony-google-mailer`.
