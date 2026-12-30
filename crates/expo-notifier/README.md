<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-expo-notifier

Port of [symfony/expo-notifier](https://github.com/symfony/expo-notifier)
(pin in `parity/packages.tsv`): the [Expo](https://expo.dev) push transport
of `php2rs-rustfony-notifier`.

```text
expo://[TOKEN@]default
```

- `ExpoTransport` posts a `PushMessage` as JSON (an optional bearer token)
  to `https://exp.host/--/api/v2/push/send`; the message id is the API's
  `data.id`.
- `ExpoOptions` sets the recipient (`to`), the push fields and the data.
- `ExpoTransportFactory` creates the transport from an `expo` DSN.

Tests: `cargo test -p symfony-expo-notifier` (a mock HTTP client; no
network).
