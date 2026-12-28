# symfony-ring-central-notifier

Port of [symfony/ring-central-notifier](https://github.com/symfony/ring-central-notifier)
(pin in `parity/packages.tsv`): the [RingCentral](https://www.ringcentral.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
ringcentral://API_TOKEN@default?from=FROM
```

- `RingCentralTransport` checks that the sender is an E.164 number, then
  posts an `SmsMessage` as JSON (bearer token) to
  `https://platform.ringcentral.com/restapi/v1.0/account/~/extension/~/sms`;
  the reply's `id` is the sent message's id.
- `RingCentralOptions` holds the country.
- `RingCentralTransportFactory` creates the transport from a
  `ringcentral` DSN.

Tests: `cargo test -p symfony-ring-central-notifier` (a mock HTTP client;
no network).
