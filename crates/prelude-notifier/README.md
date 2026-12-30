<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-prelude-notifier

Port of [symfony/prelude-notifier](https://github.com/symfony/prelude-notifier)
(pin in `parity/packages.tsv`): the [Prelude](https://prelude.so) SMS
transport of `php2rs-rustfony-notifier`.

```text
prelude://API_KEY@default?sender=SENDER
```

- `PreludeTransport` posts an `SmsMessage` with a template (the
  `template_id` option is required) as JSON (bearer token) to
  `https://api.prelude.dev/v2/notify`; the reply's `id` is the sent
  message's id.
- `PreludeOptions` holds the template, variables, locale, schedule and
  callback fields.
- `PreludeTransportFactory` creates the transport from a `prelude` DSN.

Tests: `cargo test -p symfony-prelude-notifier` (a mock HTTP client; no
network). Upstream's error test mocks a `ResponseInterface`; here a
`MockResponse` with the same status and body stands in for it.
