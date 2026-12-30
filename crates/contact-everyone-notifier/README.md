<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-contact-everyone-notifier

Port of [symfony/contact-everyone-notifier](https://github.com/symfony/contact-everyone-notifier)
(pin in `parity/packages.tsv`): the Orange Business
[Contact Everyone](https://contact-everyone.orange-business.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
contact-everyone://TOKEN@default[?diffusionname=NAME&category=CATEGORY]
```

- `ContactEveryoneTransport` sends an `SmsMessage` (the token and the
  message in the query) to
  `https://contact-everyone.orange-business.com/api/light/diffusions/sms`;
  the response body is the message id. A `from` is refused. Its errors do
  not carry the HTTP client's error (it would show the token).
- `ContactEveryoneOptions` set `diffusionname`, `category`, `locale` and
  `xcharset`.
- `ContactEveryoneTransportFactory` creates the transport from a
  `contact-everyone` DSN.

Tests: `cargo test -p symfony-contact-everyone-notifier` (a mock HTTP
client; no network).
