<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-sinch-notifier

Port of [symfony/sinch-notifier](https://github.com/symfony/sinch-notifier)
(pin in `parity/packages.tsv`): the [Sinch](https://www.sinch.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
sinch://ACCOUNT_ID:AUTH_TOKEN@default?from=FROM
```

- `SinchTransport` posts an `SmsMessage` as JSON to the batches API
  `https://sms.api.sinch.com/xms/v1/ACCOUNT_ID/batches`, with the auth
  token as a bearer token. The reply's `id` is the sent message's id.
- `SinchTransportFactory` creates the transport from a `sinch` DSN. The
  `from` option is required.

Tests: `cargo test -p symfony-sinch-notifier` (a mock HTTP client; no
network).
