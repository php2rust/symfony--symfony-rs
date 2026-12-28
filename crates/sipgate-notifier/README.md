# symfony-sipgate-notifier

Port of [symfony/sipgate-notifier](https://github.com/symfony/sipgate-notifier)
(pin in `parity/packages.tsv`): the [sipgate](https://www.sipgate.de) SMS
transport of `php2rs-rustfony-notifier`.

```text
sipgate://TOKEN_ID:TOKEN@default?senderId=SENDER_ID
```

- `SipgateTransport` posts an `SmsMessage` as a JSON body to
  `https://api.sipgate.com/v2/sessions/sms`, with HTTP basic auth. A 204
  reply means sent (the reply has no message id). The errors for 401,
  402 and 403 tell the cause; other codes give only the code.
- `SipgateTransportFactory` creates the transport from a `sipgate` DSN.
  The `senderId` option is required.

Tests: `cargo test -p symfony-sipgate-notifier` (a mock HTTP client; no
network).
