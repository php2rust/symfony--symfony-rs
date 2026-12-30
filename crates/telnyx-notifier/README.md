<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-telnyx-notifier

Port of [symfony/telnyx-notifier](https://github.com/symfony/telnyx-notifier)
(pin in `parity/packages.tsv`): the [Telnyx](https://telnyx.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
telnyx://API_KEY@default?from=FROM&messaging_profile_id=PROFILE_ID
```

- `TelnyxTransport` posts an `SmsMessage` as JSON to
  `https://api.telnyx.com/v2/messages`, with the API key as a bearer token.
  The sender is a phone number, or an alphanumeric sender id when a
  messaging profile is set; other senders are an
  `IncompleteDsnException`. A status other than 200 is an error with the
  first error's `detail`; the reply's `data.id` is the sent message's id.
- `TelnyxTransportFactory` creates the transport from a `telnyx` DSN. The
  `from` option is required; `messaging_profile_id` is optional.

Tests: `cargo test -p symfony-telnyx-notifier` (a mock HTTP client; no
network).
