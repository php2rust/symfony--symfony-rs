<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-spot-hit-notifier

Port of [symfony/spot-hit-notifier](https://github.com/symfony/spot-hit-notifier)
(pin in `parity/packages.tsv`): the [SpotHit](https://www.spot-hit.fr) SMS
transport of `php2rs-rustfony-notifier`.

```text
spothit://TOKEN@default?from=FROM&smslong=1&smslongnbr=3
```

- `SpotHitTransport` posts an `SmsMessage` as a form to
  `https://www.spot-hit.fr/api/envoyer/sms` (type `premium`), with the token
  as the `key` field. `set_sms_long()` and `set_long_nbr()` add the
  `smslong` and `smslongnbr` fields. A reply whose `resultat` is false is
  an error that holds the `erreurs` list; the reply's `id` is the sent
  message's id.
- `SpotHitTransportFactory` creates the transport from a `spothit` DSN.
  The `from`, `smslong` (a boolean) and `smslongnbr` (an integer) options
  are optional; a value that does not validate is ignored.

Tests: `cargo test -p symfony-spot-hit-notifier` (a mock HTTP client; no
network).
