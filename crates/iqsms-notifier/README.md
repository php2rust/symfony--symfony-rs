<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-iqsms-notifier

Port of [symfony/iqsms-notifier](https://github.com/symfony/iqsms-notifier)
(pin in `parity/packages.tsv`): the [Iqsms](https://iqsms.ru) SMS transport
of `php2rs-rustfony-notifier`.

```text
iqsms://LOGIN:PASSWORD@default?from=FROM
```

- `IqsmsTransport` posts an `SmsMessage` as JSON (login and password in the
  body, a random client id) to `https://api.iqsms.ru/messages/v2/send.json`;
  every message must be `accepted`, and the message id is the first
  message's `smscId`.
- `IqsmsTransportFactory` creates the transport from an `iqsms` DSN.

Tests: `cargo test -p symfony-iqsms-notifier` (a mock HTTP client; no
network).
