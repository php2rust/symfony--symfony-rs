<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-sendberry-notifier

Port of [symfony/sendberry-notifier](https://github.com/symfony/sendberry-notifier)
(pin in `parity/packages.tsv`): the [Sendberry](https://sendberry.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
sendberry://USERNAME:PASSWORD@default?auth_key=AUTH_KEY&from=FROM
```

- `SendberryTransport` checks the phone number and the sender id, then
  posts an `SmsMessage` as JSON to `https://api.sendberry.com/SMS/SEND`.
  A reply with a status other than `ok` is an error that holds the
  reply's messages; the reply's `ID` is the sent message's id.
- `SendberryTransportFactory` creates the transport from a `sendberry`
  DSN. The `auth_key` and `from` options are required.

Tests: `cargo test -p symfony-sendberry-notifier` (a mock HTTP client;
no network).
