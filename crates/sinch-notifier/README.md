# symfony-sinch-notifier

Port of [symfony/sinch-notifier](https://github.com/symfony/sinch-notifier)
(pin in `parity/packages.tsv`): the [Sinch](https://www.sinch.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
sinch://ACCOUNT_ID:AUTH_TOKEN@default?from=FROM
```

- `SinchTransport` posts an `SmsMessage` as JSON to the batches API
  `https://sms.api.sinch.com/xms/v1/ACCOUNT_ID/batches`, with the auth
  token as a bearer token. The reply's `id` is the sent message's id.
- `SinchTransportFactory` creates the transport from a `sinch` DSN. The
  `from` option is required.

Tests: `cargo test -p symfony-sinch-notifier` (a mock HTTP client; no
network).
