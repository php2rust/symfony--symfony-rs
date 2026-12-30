<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-fake-sms-notifier

Port of [symfony/fake-sms-notifier](https://github.com/symfony/fake-sms-notifier)
(pin in `parity/packages.tsv`): the FakeSms transports of
`php2rs-rustfony-notifier`, for development. They do not send an SMS.

```text
fakesms+email://MAILER_TRANSPORT?to=TO&from=FROM
fakesms+logger://default
```

- `FakeSmsEmailTransport` sends an `SmsMessage` as an e-mail with a
  `php2rs-rustfony-mailer` `MailerInterface`. A mailer transport other than
  `default` goes into the `X-Transport` header.
- `FakeSmsLoggerTransport` writes the phone number of an `SmsMessage` to a
  `psr-log` logger (level `info`).
- `FakeSmsTransportFactory` creates the transports. It needs a mailer for
  `fakesms+email` and a logger for `fakesms+logger`.
- `mailer::DummyMailer` keeps the last e-mail it got.

Tests: `cargo test -p symfony-fake-sms-notifier` (the dummy mailer and a
test logger; no network).
