<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mailjet-notifier

Port of [symfony/mailjet-notifier](https://github.com/symfony/mailjet-notifier)
(pin in `parity/packages.tsv`): the [Mailjet](https://www.mailjet.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
mailjet://FROM:TOKEN@default
```

- `MailjetTransport` sends an `SmsMessage` as JSON with a bearer token to
  `https://api.mailjet.com/v4/sms-send`.
- `MailjetTransportFactory` creates the transport from a `mailjet` DSN.

Tests: `cargo test -p symfony-mailjet-notifier` (a mock HTTP client; no
network).
