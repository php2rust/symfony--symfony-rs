<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-scaleway-key-management

Port of `symfony/scaleway-key-management` v8.2.0 (`1d4f6614`): the client of Scaleway
Key Manager.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
scaleway-kms://SECRET_KEY@default?region=fr-par
```

`ScalewayKms` encrypts, decrypts and makes data keys; `ScalewayKmsFactory` makes it
from a DSN.

Tests: `cargo test -p symfony-scaleway-key-management` (a mock HTTP client; no
network).
