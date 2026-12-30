<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-cloudflare-mailer

Port of [symfony/cloudflare-mailer](https://github.com/symfony/cloudflare-mailer)
(pin in `parity/packages.tsv`): the Cloudflare Email Sending transports
of `php2rs-rustfony-mailer`.

```text
cloudflare+api://ACCOUNT_ID:API_TOKEN@default
cloudflare+smtp://api_token:API_TOKEN@default
```

- `CloudflareApiTransport` posts an `Email` as JSON to Cloudflare's Email
  Sending API of the account, with a `Bearer` token.
- `CloudflareSmtpTransport` is an `EsmtpTransport` to Cloudflare's SMTP
  server; Cloudflare requires the literal user name `api_token`.
- `CloudflareTransportFactory` creates them from `cloudflare`,
  `cloudflare+api` and `cloudflare+smtp` DSNs.
- An error answer without `errors` gives an empty reason; PHP throws a
  `TypeError` there.

Tests: `cargo test -p symfony-cloudflare-mailer` (a mock HTTP client; no
network).
