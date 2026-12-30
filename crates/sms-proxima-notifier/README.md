<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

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
