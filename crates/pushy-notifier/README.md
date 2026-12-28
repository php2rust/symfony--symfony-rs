# symfony-pushy-notifier

Port of [symfony/pushy-notifier](https://github.com/symfony/pushy-notifier)
(pin in `parity/packages.tsv`): the [Pushy](https://pushy.me) push
transport of `php2rs-rustfony-notifier`.

```text
pushy://API_KEY@default
```

- `PushyTransport` posts a `PushMessage` as JSON to
  `https://api.pushy.me?api_key=API_KEY` (the `to` option is required);
  the reply's `id` is the sent message's id. Its errors never hold the
  request URL, so the key does not leak.
- `PushyOptions` holds the device, time to live, schedule, collapse key and
  the notification's body, badge, thread and `InterruptionLevel`.
  `with_clock()` is the `$clock` argument.
- `PushyTransportFactory` creates the transport from a `pushy` DSN.

Tests: `cargo test -p symfony-pushy-notifier` (a mock HTTP client; no
network).
