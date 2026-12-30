<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-smsc-notifier

Port of [symfony/smsc-notifier](https://github.com/symfony/smsc-notifier)
(pin in `parity/packages.tsv`): the [SMSC](https://smsc.ru) SMS transport
of `php2rs-rustfony-notifier`.

```text
smsc://LOGIN:PASSWORD@default?from=FROM
```

- `SmscTransport` posts an `SmsMessage` as a form to
  `https://smsc.ru/sys/send.php` (the login and password are form
  fields) and asks for a JSON reply. The reply's `id` is the sent
  message's id; a reply with `error` is an error with its code.
- `SmscTransportFactory` creates the transport from a `smsc` DSN. The
  `from` option is required. A DSN without a user or password gives
  PHP's `TypeError`, as upstream does.

Tests: `cargo test -p symfony-smsc-notifier` (a mock HTTP client; no
network).
