# symfony-sms-proxima-notifier

Port of [symfony/sms-proxima-notifier](https://github.com/symfony/sms-proxima-notifier)
(pin in `parity/packages.tsv`): the [SMS Proxima](https://sms-proxima.com)
texter transport of `php2rs-rustfony-notifier`.

```text
sms-proxima://TOKEN@default?from=FROM
```

- `SmsProximaTransport` sends an `SmsMessage`; `FROM` is the sender name (11
  characters at most).
- `SmsProximaOptions`: `sandbox()`, `stop()`, `time_to_send()`,
  `idempotency_key()`.

Tests: `cargo test -p symfony-sms-proxima-notifier` (a mock HTTP client; no
network).
