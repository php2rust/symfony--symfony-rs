<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-sweego-notifier

Port of [symfony/sweego-notifier](https://github.com/symfony/sweego-notifier)
(pin in `parity/packages.tsv`): the [Sweego](https://www.sweego.io) SMS
transport of `php2rs-rustfony-notifier`, and its webhook request parser.

```text
sweego://API_KEY@default?region=REGION&campaign_type=TYPE&bat=BAT&campaign_id=ID&shorten_urls=1&shorten_with_protocol=1
```

- `SweegoTransport` posts an `SmsMessage` as JSON to
  `https://api.sweego.io/send`, with the API key in the `Api-Key` header.
  The DSN settings (`SweegoSettings`) are the defaults; `SweegoOptions` on
  the message overrides them, also the region. A status other than 200 is an error; the
  first of the reply's `swg_uids` is the sent message's id.
- `SweegoTransportFactory` creates the transport from a `sweego` DSN. The
  `region` and `campaign_type` options are required.
- `webhook::SweegoRequestParser` checks the `webhook-signature` header (an
  HMAC-SHA256 of the id, timestamp and body, with a 300-second window on
  the timestamp) and turns an `sms_sent` event into a delivered
  `SmsEvent` and the `sms_clicked` and `sms_stop` events into a
  `RemoteEvent`. `with_clock()` is the `$clock` argument.

Tests: `cargo test -p symfony-sweego-notifier` (a mock HTTP client and a
mocked clock; no network).
