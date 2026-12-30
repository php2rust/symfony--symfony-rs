<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-go-ip-notifier

Port of [symfony/go-ip-notifier](https://github.com/symfony/go-ip-notifier)
(pin in `parity/packages.tsv`): the GoIP SMS gateway transport of
`php2rs-rustfony-notifier`.

```text
goip://USERNAME:PASSWORD@HOST:PORT?sim_slot=SIM_SLOT
```

- `GoIpTransport` sends an `SmsMessage` with a `GET` request (user,
  password, SIM slot, phone and text in the query) to the gateway. A reply
  must contain `Sending` and no `error`; the message id is the text after
  `; ID:`.
- `GoIpOptions` sets the SIM slot of one message.
- `GoIpTransportFactory` creates the transport from a `goip` DSN.

Tests: `cargo test -p symfony-go-ip-notifier` (a mock HTTP client; no
network).
