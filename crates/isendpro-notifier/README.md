<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-isendpro-notifier

Port of [symfony/isendpro-notifier](https://github.com/symfony/isendpro-notifier)
(pin in `parity/packages.tsv`): the [iSendPro](https://www.isendpro.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
isendpro://ACCOUNT_KEY_ID@default?from=FROM&no_stop=NO_STOP&sandbox=SANDBOX
```

- `IsendproTransport` posts an `SmsMessage` as JSON to
  `https://apirest.isendpro.com/cgi-bin/sms`. The message id is a random
  tracker that the request carries; a reply code other than 0 is an error.
- `IsendproTransportFactory` creates the transport from an `isendpro` DSN.

Tests: `cargo test -p symfony-isendpro-notifier` (a mock HTTP client; no
network).
