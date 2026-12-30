<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-kmip-key-management

Port of `symfony/kmip-key-management` v8.2.0 (`c3adf3e7`): the client of a server
that speaks KMIP 1.4, 2.0 or 2.1.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
kmip://kms.example.com:5696?cert=/etc/kmip/client.crt&key=/etc/kmip/client.key&version=2.1
```

- `KmipKms` encrypts and decrypts with AES-GCM, ChaCha20-Poly1305 or AES-GCM-SIV.
- The module `kmip` has the binary format (`Ttlv`), the requests and responses, and
  the TLS transport.
- `KmipKmsFactory` makes the client from a DSN.

Differences from PHP: TLS is rustls, not OpenSSL, so a server that offers only
cipher suites with CBC is refused. PyKMIP does this when its certificate has an RSA
key; with an EC key it offers AES-GCM. An error has no trace, so no
request or credential can be in it.

Tests: `cargo test -p symfony-kmip-key-management` (a TLS server in the test, and
upstream's wire examples). `KmipIntegrationTest` runs when `KMIP_TEST_HOST` names a
server; the commands are at the top of its file.
