# symfony-infobip-notifier

Port of [symfony/infobip-notifier](https://github.com/symfony/infobip-notifier)
(pin in `parity/packages.tsv`): the [Infobip](https://infobip.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
infobip://AUTH_TOKEN@HOST?from=FROM
```

- `InfobipTransport` posts an `SmsMessage` as JSON (header
  `Authorization: App AUTH_TOKEN`) to `https://HOST/sms/2/text/advanced`.
  The host is the account's own API host; the transport has no default
  host.
- `InfobipTransportFactory` creates the transport from an `infobip` DSN.

Tests: `cargo test -p symfony-infobip-notifier` (a mock HTTP client; no
network).
