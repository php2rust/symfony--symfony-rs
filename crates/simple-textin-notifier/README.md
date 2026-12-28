# symfony-simple-textin-notifier

Port of [symfony/simple-textin-notifier](https://github.com/symfony/simple-textin-notifier)
(pin in `parity/packages.tsv`): the [SimpleTexting](https://simpletexting.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
simpletextin://API_KEY@default?from=FROM
```

- `SimpleTextinTransport` posts an `SmsMessage` as JSON to
  `https://api-app2.simpletexting.com/v2/api/messages`, with the API key
  as a bearer token. The `from` option is the account phone when the
  message has no sender; it must be an E.164 phone number. The reply's
  `id` is the sent message's id.
- `SimpleTextinTransportFactory` creates the transport from a
  `simpletextin` DSN.

Tests: `cargo test -p symfony-simple-textin-notifier` (a mock HTTP
client; no network).
