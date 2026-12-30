<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-bandwidth-notifier

Port of [symfony/bandwidth-notifier](https://github.com/symfony/bandwidth-notifier)
(pin in `parity/packages.tsv`): the [Bandwidth](https://www.bandwidth.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
bandwidth://USERNAME:PASSWORD@default?from=FROM&account_id=ACCOUNT_ID&application_id=APPLICATION_ID[&priority=PRIORITY]
```

- `BandwidthTransport` posts an `SmsMessage` as JSON (basic auth) to
  `https://messaging.bandwidth.com/api/v2/users/ACCOUNT_ID/messages`. The
  `from` and `to` numbers must be E.164; the account id is one URL path
  segment (`rawurlencode()`, and `.`/`..` are refused).
- `BandwidthOptions` are the message's extra API fields.
- `BandwidthTransportFactory` creates the transport from a `bandwidth`
  DSN.

Tests: `cargo test -p symfony-bandwidth-notifier` (a mock HTTP client; no
network).
