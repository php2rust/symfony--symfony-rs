<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-twilio-notifier

Port of [symfony/twilio-notifier](https://github.com/symfony/twilio-notifier)
(pin in `parity/packages.tsv`): the [Twilio](https://www.twilio.com) SMS
transport of `php2rs-rustfony-notifier`, and its webhook request parser.

```text
twilio://ACCOUNT_SID:AUTH_TOKEN@default?from=FROM
```

- `TwilioTransport` posts an `SmsMessage` as a form to
  `https://api.twilio.com/2010-04-01/Accounts/<SID>/Messages.json`, with
  basic authentication. The sender must be a 2 to 11 character
  alphanumeric id or a phone number (optionally `whatsapp:`), else the
  transport throws an `InvalidArgumentException` before it sends.
  `TwilioOptions::webhook_url()` sets the `StatusCallback`. A status other
  than 201 is an error; the reply's `sid` is the sent message's id.
- `TwilioTransportFactory` creates the transport from a `twilio` DSN. The
  `from` option is required.
- `webhook::TwilioRequestParser` checks the `X-Twilio-Signature` header
  (an HMAC-SHA1 of the URL as sent and the sorted form fields) and turns a
  `delivered`, `failed` or `undelivered` status into an `SmsEvent`; other
  known statuses give no event.

Tests: `cargo test -p symfony-twilio-notifier` (a mock HTTP client; no
network).
