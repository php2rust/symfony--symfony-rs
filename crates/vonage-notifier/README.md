<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-vonage-notifier

Port of [symfony/vonage-notifier](https://github.com/symfony/vonage-notifier)
(pin in `parity/packages.tsv`): the [Vonage](https://www.vonage.com) SMS
transport of `php2rs-rustfony-notifier`, and its webhook request parser.

```text
vonage://API_KEY:API_SECRET@default?from=FROM
```

- `VonageTransport` posts an `SmsMessage` as a form (`from`, `to`, `text`,
  `api_key`, `api_secret`) to `https://rest.nexmo.com/sms/json`. A message
  with a non-zero `status` in the reply is an error that carries the
  reply's `error-text`; the first message's `message-id` is the sent
  message's id.
- `VonageTransportFactory` creates the transport from a `vonage` DSN. The
  `from` option is required.
- `webhook::VonageRequestParser` checks the `Authorization: Bearer` JWT
  (HS256 with the webhook secret, an `iat` at most 300 seconds away from
  now, and a `payload_hash` that is the SHA-256 of the body). It turns a
  `delivered` status into a delivered `SmsEvent` and a `rejected` or
  `undeliverable` status into a failed one; `submitted` gives no event.

Tests: `cargo test -p symfony-vonage-notifier` (a mock HTTP client and a
mocked clock; no network).
