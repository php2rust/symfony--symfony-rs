<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-ntfy-notifier

Port of [symfony/ntfy-notifier](https://github.com/symfony/ntfy-notifier)
(pin in `parity/packages.tsv`): the [ntfy](https://ntfy.sh) push transport
of `php2rs-rustfony-notifier`.

```text
ntfy://[USER:PASSWORD@]default/TOPIC?ssl=true
```

- `NtfyTransport` posts a `PushMessage` as JSON to the ntfy server
  (`https://ntfy.sh` by default, `http` with `ssl=false` or the older `secureHttp=off`); a user and
  password give basic auth, a password alone is a bearer token. The
  reply's `id` is the sent message's id.
- `NtfyOptions` holds the ntfy message fields (priority, tags, delay,
  actions, ...); `set_delay()` checks the date against `php2rs-rustfony-clock`.
- `NtfyTransportFactory` creates the transport from a `ntfy` DSN.

Tests: `cargo test -p symfony-ntfy-notifier` (a mock HTTP client; no
network).
