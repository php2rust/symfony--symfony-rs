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
