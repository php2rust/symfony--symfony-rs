# symfony-sms-factor-notifier

Port of [symfony/sms-factor-notifier](https://github.com/symfony/sms-factor-notifier)
(pin in `parity/packages.tsv`): the [SMSFactor](https://www.smsfactor.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
sms-factor://TOKEN@default?sender=SENDER&push_type=PUSH_TYPE
```

- `SmsFactorTransport` sends an `SmsMessage` with a GET request to
  `https://api.smsfactor.com/send`, with the API token as a bearer
  token. It makes a random message id (`gsmsmsid`, 14 hex digits) and
  gives it to the sent message. A reply with a `status` other than 1,
  invalid numbers or no sent message is an error.
- `SmsFactorPushType` is the push type: `alert` or `marketing`.
- `SmsFactorTransportFactory` creates the transport from a `sms-factor`
  DSN. An unknown `push_type` is ignored.

Tests: `cargo test -p symfony-sms-factor-notifier` (a mock HTTP client;
no network).
