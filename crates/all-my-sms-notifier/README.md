# symfony-all-my-sms-notifier

Port of [symfony/all-my-sms-notifier](https://github.com/symfony/all-my-sms-notifier)
(pin in `parity/packages.tsv`): the [AllMySms](https://www.allmysms.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
allmysms://LOGIN:APIKEY@default?from=FROM
```

- `AllMySmsTransport` posts an `SmsMessage` as JSON (basic auth) to
  `https://api.allmysms.com/sms/send/`; the sent message's info has
  `nbSms`, `balance` and `cost`.
- `AllMySmsOptions` are the message's extra API fields.
- `AllMySmsTransportFactory` creates the transport from an `allmysms` DSN.

Tests: `cargo test -p symfony-all-my-sms-notifier` (a mock HTTP client; no
network).
