<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-sevenio-notifier

Port of [symfony/sevenio-notifier](https://github.com/symfony/sevenio-notifier)
(pin in `parity/packages.tsv`): the [seven.io](https://www.seven.io) SMS
transport of `php2rs-rustfony-notifier`.

```text
sevenio://API_KEY@default?from=FROM
```

- `SevenIoTransport` posts an `SmsMessage` as JSON to
  `https://gateway.seven.io/api/sms`, with the API key in the
  `X-Api-Key` header. The `from` option is used when the message has no
  sender. A `success` code of 101 means that some recipients failed: the
  sent message's id is the id of the first recipient that was accepted.
  Other codes than 100 and 101, or no accepted recipient, are errors.
- `SevenIoTransportFactory` creates the transport from a `sevenio` DSN.

Tests: `cargo test -p symfony-sevenio-notifier` (a mock HTTP client;
no network).
