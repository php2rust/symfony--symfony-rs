<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-esendex-notifier

Port of [symfony/esendex-notifier](https://github.com/symfony/esendex-notifier)
(pin in `parity/packages.tsv`): the [Esendex](https://www.esendex.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
esendex://EMAIL:PASSWORD@default?accountreference=ACCOUNT_REFERENCE&from=FROM
```

- `EsendexTransport` posts an `SmsMessage` as JSON (basic auth) to
  `https://api.esendex.com/v1.0/messagedispatcher`; the message id is the
  first message header's `id`.
- `EsendexOptions` sets the account reference.
- `EsendexTransportFactory` creates the transport from an `esendex` DSN.

Tests: `cargo test -p symfony-esendex-notifier` (a mock HTTP client; no
network).
