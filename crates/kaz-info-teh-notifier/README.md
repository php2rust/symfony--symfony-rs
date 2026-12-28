# symfony-kaz-info-teh-notifier

Port of [symfony/kaz-info-teh-notifier](https://github.com/symfony/kaz-info-teh-notifier)
(pin in `parity/packages.tsv`): the [KazInfoTeh](https://kazinfoteh.kz)
SMS transport of `php2rs-rustfony-notifier`.

```text
kaz-info-teh://USERNAME:PASSWORD@default?sender=SENDER
```

- `KazInfoTehTransport` sends an `SmsMessage` to a Kazakhstan number (11
  digits that start with `77`) with a POST to
  `http://kazinfoteh.org:9507/api`. It reads the XML reply (SimpleXML's
  `statuscode`, `statusmessage` and `errormessage`) with `php-dom`.
- A failed request does not keep the HTTP client's exception, because its
  message has the URL with the password.
- `KazInfoTehTransportFactory` creates the transport from a `kaz-info-teh`
  DSN.

Tests: `cargo test -p symfony-kaz-info-teh-notifier` (a mock HTTP client; no
network).
