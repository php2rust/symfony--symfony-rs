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
