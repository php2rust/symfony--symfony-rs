<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-one-signal-notifier

Port of [symfony/one-signal-notifier](https://github.com/symfony/one-signal-notifier)
(pin in `parity/packages.tsv`): the [OneSignal](https://onesignal.com) push
transport of `php2rs-rustfony-notifier`.

```text
onesignal://APP_ID:API_KEY@default?defaultRecipientId=RECIPIENT_ID
```

- `OneSignalTransport` posts a `PushMessage` as JSON (header
  `Authorization: Basic API_KEY`) to
  `https://onesignal.com/api/v1/notifications`, to a subscription id or,
  with `is_external_user_id`, to an external user id; the reply's `id` is
  the sent message's id.
- `OneSignalOptions` holds the headings, contents, data, send time and
  recipient.
- `OneSignalTransportFactory` creates the transport from a `onesignal` DSN.

Tests: `cargo test -p symfony-one-signal-notifier` (a mock HTTP client; no
network). `testOneSignalOptions` gives its date as ISO 8601: the compat
date parser does not read `Thu Sep 24 2015 14:00:00 GMT-0700 (PDT)`.
