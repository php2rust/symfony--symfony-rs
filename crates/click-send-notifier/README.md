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
