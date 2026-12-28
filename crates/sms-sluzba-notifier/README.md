# symfony-sms-sluzba-notifier

Port of [symfony/sms-sluzba-notifier](https://github.com/symfony/sms-sluzba-notifier)
(pin in `parity/packages.tsv`): the [sms-sluzba.cz](https://www.sms-sluzba.cz)
SMS transport of `php2rs-rustfony-notifier`.

```text
sms-sluzba://USERNAME:PASSWORD@default
```

- `SmsSluzbaTransport` posts an `SmsMessage` as a form to the XML API
  `https://smsgateapi.sms-sluzba.cz/apixml30/receiver` (the login is in
  the query) and reads the XML reply with `php2rs-rustfony-serializer`'s
  `XmlEncoder`. A reply `message` text is an error; else
  `message.id` is the sent message's id. Errors never hold the request
  URL, so the password does not leak.
- `SmsSluzbaOptions::send_at()` schedules the message (Europe/Prague
  time).
- `SmsSluzbaTransportFactory` creates the transport from a `sms-sluzba`
  DSN.

Tests: `cargo test -p symfony-sms-sluzba-notifier` (a mock HTTP client;
no network).
