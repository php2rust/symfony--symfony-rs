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
