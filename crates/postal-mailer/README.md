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
