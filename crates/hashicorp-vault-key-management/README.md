<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-hashicorp-vault-key-management

Port of `symfony/hashicorp-vault-key-management` v8.2.3 (`75fad903`): the client
of the Transit secrets engine of HashiCorp Vault.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
hashicorp-vault-transit://TOKEN@vault.example.com?mount=transit
```

- `TransitKms` encrypts, decrypts and makes data keys.
- `StaticTokenProvider` and `KubernetesAuthTokenProvider` give the token.
- `TransitKmsFactory` makes the client from a DSN.

Tests: `cargo test -p symfony-hashicorp-vault-key-management` (a mock HTTP
client). `TransitKmsIntegrationTest` runs when `HASHICORP_VAULT_TEST_ADDR` names
a server; the commands are at the top of its file.
