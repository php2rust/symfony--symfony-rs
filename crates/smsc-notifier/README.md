# symfony-smsc-notifier

Port of [symfony/smsc-notifier](https://github.com/symfony/smsc-notifier)
(pin in `parity/packages.tsv`): the [SMSC](https://smsc.ru) SMS transport
of `php2rs-rustfony-notifier`.

```text
smsc://LOGIN:PASSWORD@default?from=FROM
```

- `SmscTransport` posts an `SmsMessage` as a form to
  `https://smsc.ru/sys/send.php` (the login and password are form
  fields) and asks for a JSON reply. The reply's `id` is the sent
  message's id; a reply with `error` is an error with its code.
- `SmscTransportFactory` creates the transport from a `smsc` DSN. The
  `from` option is required. A DSN without a user or password gives
  PHP's `TypeError`, as upstream does.

Tests: `cargo test -p symfony-smsc-notifier` (a mock HTTP client; no
network).
