<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-aws-key-management

Port of `symfony/aws-key-management` v8.2.0 (`c3ae7a14`): the client of AWS KMS,
on the port of async-aws/kms.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
aws-kms://ACCESS_KEY:SECRET_KEY@default?region=eu-west-1
```

`AwsKms` encrypts, decrypts and makes data keys; `AwsKmsFactory` makes it from a
DSN. Without keys in the DSN, the credentials come from the usual AWS places.

Tests: `cargo test -p symfony-aws-key-management` (a mock HTTP client; no
network).
