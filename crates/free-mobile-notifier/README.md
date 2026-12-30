<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-free-mobile-notifier

Port of [symfony/free-mobile-notifier](https://github.com/symfony/free-mobile-notifier)
(pin in `parity/packages.tsv`): the [Free Mobile](https://mobile.free.fr)
SMS transport of `php2rs-rustfony-notifier`. It sends SMS messages to the account's
own phone number only.

```text
freemobile://LOGIN:API_KEY@default?phone=PHONE
```

- `FreeMobileTransport` posts an `SmsMessage` (login, key and text in the
  query) to `https://smsapi.free-mobile.fr/sendmsg`. It supports a message
  to its own phone number (`+33` is read as `0`) without a `from`.
- `FreeMobileTransportFactory` creates the transport from a `freemobile`
  DSN.

Tests: `cargo test -p symfony-free-mobile-notifier` (a mock HTTP client; no
network).
