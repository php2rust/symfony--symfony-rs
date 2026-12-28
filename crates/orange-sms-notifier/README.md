# symfony-orange-sms-notifier

Port of [symfony/orange-sms-notifier](https://github.com/symfony/orange-sms-notifier)
(pin in `parity/packages.tsv`): the [Orange](https://developer.orange.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
orange-sms://CLIENT_ID:CLIENT_SECRET@default?from=FROM&sender_name=SENDER_NAME
```

- `OrangeSmsTransport` gets an OAuth access token from
  `https://api.orange.com/oauth/v3/token` (client credentials), then posts
  an `SmsMessage` as JSON to
  `https://api.orange.com/smsmessaging/v1/outbound/tel:FROM/requests`.
- `OrangeSmsTransportFactory` creates the transport from an `orange-sms`
  DSN.

Tests: `cargo test -p symfony-orange-sms-notifier` (a mock HTTP client; no
network).
