<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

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
