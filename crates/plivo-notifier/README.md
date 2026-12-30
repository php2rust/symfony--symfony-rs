<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-plivo-notifier

Port of [symfony/plivo-notifier](https://github.com/symfony/plivo-notifier)
(pin in `parity/packages.tsv`): the [Plivo](https://www.plivo.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
plivo://AUTH_ID:AUTH_TOKEN@default?from=FROM
```

- `PlivoTransport` checks the sender (a 2 to 11 character alphanumeric ID
  or an E.164 number), then posts an `SmsMessage` as JSON (basic auth) to
  `https://api.plivo.com/v1/Account/AUTH_ID/Message/`; on `202` the
  reply's first `message_uuid` is the sent message's id.
- `PlivoOptions` is the message's extra API fields.
- `PlivoTransportFactory` creates the transport from a `plivo` DSN.

Tests: `cargo test -p symfony-plivo-notifier` (a mock HTTP client; no
network).
