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
