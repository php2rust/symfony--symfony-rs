<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-scaleway-mailer

Port of [symfony/scaleway-mailer](https://github.com/symfony/scaleway-mailer)
(pin in `parity/packages.tsv`): the Scaleway Transactional Email
transports and webhook of `php2rs-rustfony-mailer`.

```text
scaleway+api://PROJECT_ID:TOKEN@default[?region=fr-par]
scaleway+smtp://PROJECT_ID:TOKEN@default
```

- `ScalewayApiTransport` posts an `Email` as JSON to
  `https://api.scaleway.com/transactional-email/v1alpha1/regions/REGION/emails`
  with the `X-Auth-Token` header.
- `ScalewaySmtpTransport` is an `EsmtpTransport` to `smtp.tem.scw.cloud:465`.
- `ScalewayTransportFactory` creates them from `scaleway`, `scaleway+api`,
  `scaleway+smtp` and `scaleway+smtps` DSNs.
- `ScalewayRequestParser` (a webhook `AbstractRequestParser`) reads the
  signed messages of Scaleway Topics and Events. The secret is the topic's
  ARN. It fetches the signing certificate from Scaleway's own host only
  (cached with `with_cache()`), checks that an authority of
  `resources/sns-trust-chain.pem` issued it, then checks the RSA signature
  and the timestamp (8 hours). It confirms a subscription itself, and
  `ScalewayPayloadConverter` turns an event into a `MailerDeliveryEvent`
  or a `MailerEngagementEvent`.

The certificate checks (`src/webhook/certificate.rs`) accept less than
PHP's `openssl_x509_checkpurpose()`: only RSA keys and signatures, and only
the authorities of the trust chain file (PHP also trusts the system's
authorities).

Tests: `cargo test -p symfony-scaleway-mailer` (a mock HTTP client; no
network).
`tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
