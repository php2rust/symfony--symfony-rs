<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-google-mailer

Port of [symfony/google-mailer](https://github.com/symfony/google-mailer)
(pin in `parity/packages.tsv`): the Gmail transport of `php2rs-rustfony-mailer`.

```text
gmail+smtp://USERNAME:APP_PASSWORD@default
```

- `GmailSmtpTransport` is an `EsmtpTransport` to `smtp.gmail.com:465`.
- `GmailTransportFactory` creates it from `gmail`, `gmail+smtp` and
  `gmail+smtps` DSNs.
- `GmailApiTransport` (`gmail+api`) posts the raw message to the Gmail API;
  `TokenManager` gets the OAuth2 token of a service account (an RS256
  signed JWT).

Tests: `cargo test -p symfony-google-mailer`.
