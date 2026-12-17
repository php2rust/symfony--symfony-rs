# symfony-firebase-notifier

Port of [symfony/firebase-notifier](https://github.com/symfony/firebase-notifier)
(pin in `parity/packages.tsv`): the [Firebase](https://firebase.google.com)
Cloud Messaging transport of `symfony-notifier`.

```text
firebase://USERNAME:PASSWORD@default
```

- `FirebaseTransport` posts a `ChatMessage` as JSON (header
  `Authorization: key=USERNAME:PASSWORD`) to
  `https://fcm.googleapis.com/fcm/send`; the message id is the first
  result's `message_id`.
- `FirebaseOptions` (the abstract class, usable as an anonymous subclass)
  and `notification::{AndroidNotification, IOSNotification,
  WebNotification}` set the recipient, the notification fields and the
  data.
- `FirebaseTransportFactory` creates the transport from a `firebase` DSN.

Tests: `cargo test -p symfony-firebase-notifier` (a mock HTTP client; no
network).
