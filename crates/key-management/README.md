<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony KeyManagement

Port of `symfony/key-management` v8.2.1 (`50b69f98`): encryption with the
keys of a key management service (KMS), envelope encryption with data keys,
stores of data keys, and blind indexes.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::SodiumKms;
use php2rs_rustfony_key_management::{DecrypterInterface, EncrypterInterface};

let kms = SodiumKms::new(Arc::new(InMemoryKeyLoader::new([("app", [7u8; 32])])));
let ciphertext = kms.encrypt(b"app", b"a secret", b"").unwrap();
assert_eq!(kms.decrypt(&ciphertext, b"").unwrap(), b"a secret");
```

| Contract | Module |
|---|---|
| Clients: `EncrypterInterface`, `DecrypterInterface`, `DataKeyGeneratorInterface`, `CompositeKms` (several clients, retired ones for reads only) | `kms`, `composite_kms` |
| Keys in the application: `OpenSslKms` (AES-256-GCM), `SodiumKms` (XChaCha20-Poly1305), `SealedBoxKms`, with their DSN factories and key loaders | `local`, `key_loader` |
| `Dsn`, `KmsFactoryInterface`, `FactoryRegistry` | `dsn`, `factory` |
| Envelopes: `EnvelopeEncrypter` (the wrapped key in each envelope), `StoredEnvelopeEncrypter` (the keys in a store), the binary format | `envelope`, `envelope_encrypter`, `stored_envelope_encrypter` |
| `DataKeyStoreInterface` and `DataKey`, whose bytes are wiped when the last holder releases them | `data_key_store`, `data_key` |
| Blind indexes and their projections | `blind_index` |
| Traced clients and the profiler's collector (feature `data-collector`) | `debug`, `data_collector` |
| The four console commands (feature `console`) | `command` |
| `EnvelopeNormalizer` (feature `serializer`) | `serializer` |
| `KeyManagementBundle`, its compiler passes and the constructors of its services (feature `dependency-injection`) | `bundle`, `dependency_injection` |
| Test doubles (feature `test`): `InMemoryKms`, `InMemoryDataKeyStore`, `SwitchableKms` | `test` |

## Differences from PHP

- An error has no arguments of the calls, so PHP's `#[SensitiveParameter]`
  and the tests about stack traces have no counterpart.
- What a client can do (data keys, tracing) is said by a method, not by the
  interfaces that its class has.
- `DataKey::use()` is `use_key()`, and `all()` of a store gives a list.
- A traced call through a trait object has no call site.
- PHP's bundle finds the bridges with `class_exists()`. Here an application
  calls `dependency_injection::register_classes()` of each bridge that it uses
  on the class registry of its kernel. The bridges for Doctrine take the
  functions that read a connection, a type or an entity manager of the
  application's container.
