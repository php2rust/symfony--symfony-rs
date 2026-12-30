<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-smsapi-notifier

Port of [symfony/smsapi-notifier](https://github.com/symfony/smsapi-notifier)
(pin in `parity/packages.tsv`): the [SMSAPI](https://www.smsapi.pl) SMS
transport of `php2rs-rustfony-notifier`.

```text
smsapi://TOKEN@default?from=FROM&fast=0&test=0
```

- `SmsapiTransport` posts an `SmsMessage` as a form to
  `https://api.smsapi.pl/sms.do`, with the token as a bearer token.
  `set_fast()` and `set_test()` set the `fast` and `test` flags. The id
  of the first `list` entry of the reply is the sent message's id; a
  reply with `error`, a status other than 200 or a body that is not JSON
  is an error.
- `SmsapiTransportFactory` creates the transport from a `smsapi` DSN.

Tests: `cargo test -p symfony-smsapi-notifier` (a mock HTTP client; no
network).
