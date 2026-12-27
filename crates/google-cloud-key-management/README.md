# symfony-google-cloud-key-management

Port of `symfony/google-cloud-key-management` v8.2.0 (`190dbfa4`): the client of
Google Cloud KMS.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
gcp-kms://default?credentials=/path/to/service-account.json
```

- `GoogleCloudKms` encrypts and decrypts, with the CRC32C checks of the service.
- `ServiceAccountTokenProvider` gets the access token with a signed JWT; another
  `TokenProviderInterface` can take its place.
- `GoogleCloudKmsFactory` makes the client from a DSN.

Difference from PHP: a private key must be an RSA key as PEM text, which is what
Google gives. PHP's OpenSSL reads more formats.

Tests: `cargo test -p symfony-google-cloud-key-management` (a mock HTTP
client; no network).
