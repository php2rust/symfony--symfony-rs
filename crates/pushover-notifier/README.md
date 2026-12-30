<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-pushover-notifier

Port of [symfony/pushover-notifier](https://github.com/symfony/pushover-notifier)
(pin in `parity/packages.tsv`): the [Pushover](https://pushover.net) push
transport of `php2rs-rustfony-notifier`.

```text
pushover://USER_KEY:APP_TOKEN@default
```

- `PushoverTransport` posts a `PushMessage` as a form to
  `https://api.pushover.net/1/messages.json`; the reply's `request` is the
  sent message's id.
- `PushoverOptions` holds the device, priority (-2 to 2), sound, URL,
  timestamp and HTML flag.
- `PushoverTransportFactory` creates the transport from a `pushover` DSN.

Tests: `cargo test -p symfony-pushover-notifier` (a mock HTTP client; no
network).
