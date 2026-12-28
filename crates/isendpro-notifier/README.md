# symfony-isendpro-notifier

Port of [symfony/isendpro-notifier](https://github.com/symfony/isendpro-notifier)
(pin in `parity/packages.tsv`): the [iSendPro](https://www.isendpro.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
isendpro://ACCOUNT_KEY_ID@default?from=FROM&no_stop=NO_STOP&sandbox=SANDBOX
```

- `IsendproTransport` posts an `SmsMessage` as JSON to
  `https://apirest.isendpro.com/cgi-bin/sms`. The message id is a random
  tracker that the request carries; a reply code other than 0 is an error.
- `IsendproTransportFactory` creates the transport from an `isendpro` DSN.

Tests: `cargo test -p symfony-isendpro-notifier` (a mock HTTP client; no
network).
