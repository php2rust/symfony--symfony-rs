<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-smsmode-notifier

Port of [symfony/smsmode-notifier](https://github.com/symfony/smsmode-notifier)
(pin in `parity/packages.tsv`): the [Smsmode](https://www.smsmode.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
smsmode://API_KEY@default?from=FROM
```

- `SmsmodeTransport` posts an `SmsMessage` as JSON to
  `https://rest.smsmode.com/sms/v1/messages`, with the API key in the
  `X-Api-Key` header. The sender must be 1 to 11 letters, digits or
  spaces, else the transport throws an `InvalidArgumentException` before
  it sends. A status other than 201 is an error that holds the reply body;
  the reply's `messageId` is the sent message's id.
- `SmsmodeOptions` adds `refClient` and `sentDate` to the request body.
- `SmsmodeTransportFactory` creates the transport from a `smsmode` DSN.
  The `from` option is required.

Tests: `cargo test -p symfony-smsmode-notifier` (a mock HTTP client; no
network).
