<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-octopush-notifier

Port of [symfony/octopush-notifier](https://github.com/symfony/octopush-notifier)
(pin in `parity/packages.tsv`): the [Octopush](https://www.octopush.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
octopush://USER_LOGIN:API_KEY@default?from=FROM&type=TYPE
```

- `OctopushTransport` posts an `SmsMessage` as a form to
  `https://www.octopush-dm.com/api/sms/json`; the reply's `ticket` is the
  sent message's id, and an `error_code` other than `000` is an error.
- `OctopushTransportFactory` creates the transport from an `octopush` DSN.

Tests: `cargo test -p symfony-octopush-notifier` (a mock HTTP client; no
network).
