<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-postal-mailer

Port of [symfony/postal-mailer](https://github.com/symfony/postal-mailer)
(pin in `parity/packages.tsv`): the [Postal](https://docs.postalserver.io)
API transport of `php2rs-rustfony-mailer`.

```text
postal+api://API_TOKEN@HOST[:PORT]
```

- `PostalApiTransport` sends an `Email` as JSON to
  `https://HOST[:PORT]/api/v1/send/message`, with the `X-Server-API-Key`
  header.
- `PostalTransportFactory` creates it from a `postal` or `postal+api` DSN
  (the token is the DSN's password, or its user).

Tests: `cargo test -p symfony-postal-mailer` (a mock HTTP client; no
network).
