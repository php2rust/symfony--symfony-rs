<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-lox24-notifier

Port of [symfony/lox24-notifier](https://github.com/symfony/lox24-notifier)
(pin in `parity/packages.tsv`): the [LOX24](https://www.lox24.eu) SMS
transport of `php2rs-rustfony-notifier` and its webhook request parser.

```text
lox24://USER:TOKEN@default?from=FROM
```

- `Lox24Transport` sends an `SmsMessage` (text or voice) as JSON to
  `https://api.lox24.eu/sms`; the reply's `uuid` is the sent message's id.
  The sender must be a phone number, a short code or an alphanumeric id.
- `Lox24Options` (with the `Type` and `VoiceLanguage` enums) sets the
  delivery time, the voice language, text deletion, the message type and
  callback data.
- `webhook::Lox24RequestParser` turns LOX24's JSON webhook (checked
  against the `X-LOX24-Token` header when a secret is set) into a
  `SmsEvent` (`delivered` or `failed`), no event for pending codes, or a
  plain `RemoteEvent` for other event names.
- `Lox24TransportFactory` creates the transport from a `lox24` DSN.

Tests: `cargo test -p symfony-lox24-notifier` (a mock HTTP client; no
network).
