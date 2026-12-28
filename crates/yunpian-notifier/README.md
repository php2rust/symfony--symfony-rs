# symfony-yunpian-notifier

Port of [symfony/yunpian-notifier](https://github.com/symfony/yunpian-notifier)
(pin in `parity/packages.tsv`): the [Yunpian](https://www.yunpian.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
yunpian://APIKEY@default
```

- `YunpianTransport` posts an `SmsMessage` as a form (`apikey`, `mobile`,
  `text`) to `https://sms.yunpian.com/v2/sms/single_send.json`. As
  upstream, it always sends to that host, also when a custom host is set.
  A message with a `from` is an `InvalidArgumentException`; a reply that
  is not JSON, or with a non-zero `code`, is a `TransportException`.
- `YunpianTransportFactory` creates the transport from a `yunpian` DSN.

Tests: `cargo test -p symfony-yunpian-notifier` (a mock HTTP client; no
network).
