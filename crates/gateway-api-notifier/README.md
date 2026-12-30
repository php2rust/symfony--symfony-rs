<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-gateway-api-notifier

Port of [symfony/gateway-api-notifier](https://github.com/symfony/gateway-api-notifier)
(pin in `parity/packages.tsv`): the [GatewayAPI](https://gatewayapi.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
gatewayapi://TOKEN@default?from=FROM
```

- `GatewayApiTransport` posts an `SmsMessage` as JSON (the token as basic
  auth user) to `https://gatewayapi.com/rest/mtsms`; the message id is the
  first of the API's `ids`.
- `GatewayApiOptions` sets the class, the user reference, the callback URL
  and the label.
- `GatewayApiTransportFactory` creates the transport from a `gatewayapi`
  DSN.

Tests: `cargo test -p symfony-gateway-api-notifier` (a mock HTTP client; no
network).
