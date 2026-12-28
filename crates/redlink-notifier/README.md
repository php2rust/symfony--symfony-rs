# symfony-redlink-notifier

Port of [symfony/redlink-notifier](https://github.com/symfony/redlink-notifier)
(pin in `parity/packages.tsv`): the [Redlink](https://redlink.pl) SMS
transport of `php2rs-rustfony-notifier`.

```text
redlink://API_TOKEN:APP_TOKEN@default?from=SENDER&version=API_VERSION
```

- `RedlinkTransport` posts an `SmsMessage` as JSON (headers
  `Authorization` and `Application-Key`) to
  `https://api.redlink.pl/API_VERSION/sms`; the reply's first `externalId`
  is the sent message's id.
- `RedlinkOptions` holds the validity, schedule time, type, short link,
  webhook URL and external id.
- `RedlinkTransportFactory` creates the transport from a `redlink` DSN.

Tests: `cargo test -p symfony-redlink-notifier` (a mock HTTP client; no
network).
