<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-termii-notifier

Port of [symfony/termii-notifier](https://github.com/symfony/termii-notifier)
(pin in `parity/packages.tsv`): the [Termii](https://termii.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
termii://API_KEY@default?from=FROM&channel=CHANNEL
```

- `TermiiTransport` posts an `SmsMessage` as JSON to
  `https://api.ng.termii.com/api/sms/send`, with the API key in the body.
  The sender must be a 3 to 11 character alphanumeric id or a phone number,
  else the transport throws an `InvalidArgumentException` before it sends.
  A status other than 200 is an error with the reply's `message`; the
  reply's `message_id` is the sent message's id.
- `TermiiOptions` sets the `channel`, `type` and `media` of the message.
- `TermiiTransportFactory` creates the transport from a `termii` DSN. The
  `from` and `channel` options are required.

Tests: `cargo test -p symfony-termii-notifier` (a mock HTTP client; no
network).
