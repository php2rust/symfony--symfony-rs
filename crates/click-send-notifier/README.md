<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-click-send-notifier

Port of [symfony/click-send-notifier](https://github.com/symfony/click-send-notifier)
(pin in `parity/packages.tsv`): the [ClickSend](https://www.clicksend.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
clicksend://API_USERNAME:API_KEY@default[?from=FROM&source=SOURCE&list_id=LIST_ID&from_email=FROM_EMAIL]
```

- `ClickSendTransport` posts an `SmsMessage` as JSON (basic auth) to
  `https://rest.clicksend.com/v3/sms/send`. The sender must be a phone
  number (E.164), a short code or an alphanumeric id; with a list id the
  message goes to the list instead of the phone number.
- `ClickSendOptions` are the message's extra API fields.
- `ClickSendTransportFactory` creates the transport from a `clicksend`
  DSN.

Tests: `cargo test -p symfony-click-send-notifier` (a mock HTTP client; no
network).
