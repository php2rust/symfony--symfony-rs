<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-unifonic-notifier

Port of [symfony/unifonic-notifier](https://github.com/symfony/unifonic-notifier)
(pin in `parity/packages.tsv`): the [Unifonic](https://www.unifonic.com) SMS
transport of `php2rs-rustfony-notifier`.

```text
unifonic://APP_SID@default?from=FROM
```

- `UnifonicTransport` posts an `SmsMessage` as a form to
  `https://el.cloud.unifonic.com/rest/SMS/messages`, with the app SID in
  the body. The message's sender, else the DSN's `from`, is the
  `SenderID`. A status other than 200, or a reply whose `success` is not
  `true`, is an error.
- `UnifonicTransportFactory` creates the transport from a `unifonic` DSN.
  The `from` option is optional.

Tests: `cargo test -p symfony-unifonic-notifier` (a mock HTTP client; no
network).
