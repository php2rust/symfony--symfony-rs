<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-firebase-notifier

Port of [symfony/firebase-notifier](https://github.com/symfony/firebase-notifier)
(pin in `parity/packages.tsv`): the [Firebase](https://firebase.google.com)
Cloud Messaging transport of `php2rs-rustfony-notifier`.

```text
firebase://CLIENT_EMAIL@default?project_id=PROJECT_ID&private_key_id=PRIVATE_KEY_ID&private_key=PRIVATE_KEY
```

- `FirebaseTransport` posts a `ChatMessage` as JSON to the Cloud Messaging
  v1 API. The DSN has the values of a service account's JSON key file; they
  sign the JWT of the `Authorization` header (RS256). The private key must
  be an RSA key as PEM text (PHP's OpenSSL also loads other keys and
  `file://` paths). RSA signing uses the `rsa` crate with blinding; its
  timing advisory RUSTSEC-2023-0071 has no fix.
- `FirebaseOptions` sets the target (`TargetType`: a token, a topic or a
  condition), the notification fields, the data and the options of each
  platform (`android()`, `apns()`, `webpush()`).
- `notification::{AndroidNotification, IOSNotification, WebNotification}`
  and the `firebase://USERNAME:PASSWORD@default` DSN are deprecated, as
  upstream since 8.2.
- `FirebaseTransportFactory` creates the transport from a `firebase` DSN.

Tests: `cargo test -p symfony-firebase-notifier` (a mock HTTP client; no
network).
