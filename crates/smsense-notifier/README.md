<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-smsense-notifier

Port of [symfony/smsense-notifier](https://github.com/symfony/smsense-notifier)
(pin in `parity/packages.tsv`): the [SMSense](https://smsense.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
smsense://AUTH_TOKEN@default?from=FROM
```

- `SmsenseTransport` posts an `SmsMessage` to
  `https://rest.smsense.com/rest/send_sms`, with the sender, text and
  phone number as separate query parameters and the token as a bearer
  token. The reply's `message_id` is the sent message's id; a status
  other than 200 is an error that holds the reply body.
- `SmsenseTransportFactory` creates the transport from a `smsense` DSN.
  The `from` option is required.

Tests: `cargo test -p symfony-smsense-notifier` (a mock HTTP client; no
network).
