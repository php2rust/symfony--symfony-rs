# symfony-sms-biuras-notifier

Port of [symfony/sms-biuras-notifier](https://github.com/symfony/sms-biuras-notifier)
(pin in `parity/packages.tsv`): the [SmsBiuras](https://www.smsbiuras.lt)
SMS transport of `php2rs-rustfony-notifier`.

```text
smsbiuras://UID:API_KEY@default?from=FROM&test_mode=0
```

- `SmsBiurasTransport` sends an `SmsMessage` with a GET request to
  `https://savitarna.smsbiuras.lt/api` (the credentials are in the
  query). A reply `OK: <id>` gives the message id; `ERROR: <code>` gives
  an error with the text of that code. Errors never hold the request
  URL, so the API key does not leak.
- `SmsBiurasTransportFactory` creates the transport from a `smsbiuras`
  DSN. The `from` option is required; `test_mode` is optional.

Tests: `cargo test -p symfony-sms-biuras-notifier` (a mock HTTP client;
no network).
