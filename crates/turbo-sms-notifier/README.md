<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-turbo-sms-notifier

Port of [symfony/turbo-sms-notifier](https://github.com/symfony/turbo-sms-notifier)
(pin in `parity/packages.tsv`): the [TurboSMS](https://turbosms.ua) SMS
transport of `php2rs-rustfony-notifier`.

```text
turbosms://AUTH_TOKEN@default?from=FROM
```

- `TurboSmsTransport` posts an `SmsMessage` as JSON to
  `https://api.turbosms.ua/message/send.json`, with the token as a bearer
  token. A sender longer than 20 characters, or a text longer than 1521
  characters (661 when it holds a Cyrillic letter), is a
  `LengthException`. A reply without a message id is an error with the
  reply's code and status.
- `TurboSmsTransportFactory` creates the transport from a `turbosms` DSN.
  The `from` option is required.

Tests: `cargo test -p symfony-turbo-sms-notifier` (a mock HTTP client; no
network).
