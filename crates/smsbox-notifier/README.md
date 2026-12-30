<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-smsbox-notifier

Port of [symfony/smsbox-notifier](https://github.com/symfony/smsbox-notifier)
(pin in `parity/packages.tsv`): the [SMSBOX](https://www.smsbox.net) SMS
transport of `php2rs-rustfony-notifier`, and its delivery-report webhook.

```text
smsbox://API_KEY@default?mode=MODE&strategy=STRATEGY&sender=SENDER
```

- `SmsboxTransport` posts an `SmsMessage` as a form to
  `https://api.smsbox.pro/1.1/api.php`. A reply `OK <id>` gives the
  message id. The options can schedule the message, limit the days and
  hours, and fill message variables.
- `SmsboxOptions` holds the options. PHP keeps the `dateTime()` object
  in the options array; here an array holds values only, so it is kept
  beside the array (`get_date_time()`) and `to_array()` leaves it out.
  `dest_iso()` checks the code with `php2rs-rustfony-intl`'s `Countries`.
- `enums` holds the `Enum\` namespace: `Charset`, `Day`, `Encoding`,
  `Mode`, `Strategy`, `Udh`.
- `webhook::SmsboxRequestParser` turns a delivery report (a GET from
  one of the provider IPs) into an `SmsEvent`.
- `SmsboxTransportFactory` creates the transport from a `smsbox` DSN.
  `mode` and `strategy` are required; `sender` is required in `Expert`
  mode.

Upstream behavior kept as is: the transport compares the `mode` option
(a string) with `Mode::Expert` (an enum), which is never true, so it
never sends `origine`; `Day::isBeforeOrEqualTo()` uses `<`.

Tests: `cargo test -p symfony-smsbox-notifier` (a mock HTTP client; no
network).
