<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-infobip-notifier

Port of [symfony/infobip-notifier](https://github.com/symfony/infobip-notifier)
(pin in `parity/packages.tsv`): the [Infobip](https://infobip.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
infobip://AUTH_TOKEN@HOST?from=FROM
```

- `InfobipTransport` posts an `SmsMessage` as JSON (header
  `Authorization: App AUTH_TOKEN`) to `https://HOST/sms/2/text/advanced`.
  The host is the account's own API host; the transport has no default
  host.
- `InfobipTransportFactory` creates the transport from an `infobip` DSN.

Tests: `cargo test -p symfony-infobip-notifier` (a mock HTTP client; no
network).
