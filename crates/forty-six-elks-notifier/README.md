<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-forty-six-elks-notifier

Port of [symfony/forty-six-elks-notifier](https://github.com/symfony/forty-six-elks-notifier)
(pin in `parity/packages.tsv`): the [46elks](https://46elks.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
forty-six-elks://API_USERNAME:API_PASSWORD@default?from=FROM
```

- `FortySixElksTransport` posts an `SmsMessage` as a form (basic auth) to
  `https://api.46elks.com/a1/sms`; the message id is the API's `id`.
- `FortySixElksTransportFactory` creates the transport from a
  `forty-six-elks` DSN.

Tests: `cargo test -p symfony-forty-six-elks-notifier` (a mock HTTP client;
no network).
