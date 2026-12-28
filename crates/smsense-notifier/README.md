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
