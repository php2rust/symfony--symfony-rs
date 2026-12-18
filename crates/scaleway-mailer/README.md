# symfony-scaleway-mailer

Port of [symfony/scaleway-mailer](https://github.com/symfony/scaleway-mailer)
(pin in `parity/packages.tsv`): the Scaleway Transactional Email
transports of `symfony-mailer`.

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

Tests: `cargo test -p symfony-scaleway-mailer` (a mock HTTP client; no
network).
