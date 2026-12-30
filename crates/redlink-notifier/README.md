<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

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
