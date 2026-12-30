<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-light-sms-notifier

Port of [symfony/light-sms-notifier](https://github.com/symfony/light-sms-notifier)
(pin in `parity/packages.tsv`): the [LightSms](https://www.lightsms.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
lightsms://LOGIN:TOKEN@default?from=PHONE
```

- `LightSmsTransport` sends an `SmsMessage` with a GET to
  `https://www.lightsms.com/external/get/send.php`. The query has the
  login, the phone (`+` becomes `00`), the sender, the text, the time and
  a signature: `md5()` of the values in key order and the token
  (`md-5` crate).
- The reply's `error` code becomes upstream's error text; `id_sms` is the
  sent message's id.
- A failed request does not keep the HTTP client's exception, because its
  message has the URL with the login and the signature.
- `LightSmsTransportFactory` creates the transport from a `lightsms` DSN.

Tests: `cargo test -p symfony-light-sms-notifier` (a mock HTTP client; no
network).
