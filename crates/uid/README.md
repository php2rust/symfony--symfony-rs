<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Uid

Private workspace crate: a port of `symfony/uid` v8.2.1 (`980a866e`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use php2rs_rustfony_uid::{AbstractUid, Uuid, UuidClass};

let uuid = Uuid::from_string(b"017f22e2-79b0-7cc3-98c4-dc0c0c07398f").unwrap();
assert_eq!(UuidClass::V7, uuid.class());
assert_eq!("1BihbxwwQ4NZZpKRH9JDCz", uuid.to_base58());
```

| Contract | Source | Evidence |
|---|---|---|
| `Uuid` and its classes (`NilUuid`, `MaxUuid`, `UuidV1` to `UuidV8`) as one type with a class: `fromString()` from RFC 4122, base-58, base-32 and binary forms, `isValid()` per format and class, the `to*()` forms, `getDateTime()`, `getNode()`, `toV6()`, `toV7()`, an application's subclass by name (of `Uuid`, or of another class: `uuid::Static::SubclassOf`, with the parent's `TYPE` and constructor) | `Uuid.php`, `UuidV*.php` | UuidTest |
| `Ulid`, `NilUlid`, `MaxUlid` | `Ulid.php` | UlidTest |
| The generators and the state PHP keeps in static properties (one copy per thread here, as one per PHP process): symfony/polyfill-uuid's time UUIDs (no APCu), UuidV1's clock sequence for given times, UuidV6's random node, UuidV7's sub-millisecond bits and seeded increments, the ULID random part that grows by 1 within a millisecond; `microtime()` follows the mocked clock of `php2rs_compatibility_tools::value::clock` | `UuidV1.php`, `UuidV4.php`, `UuidV6.php`, `UuidV7.php`, `Ulid.php` | UuidTest, UlidTest (the `time-sensitive` tests) |
| `BinaryUtil` (base conversions, UUID timestamps before and after 1970) | `BinaryUtil.php` | UuidTest |
| `Uuid47Transformer` (SipHash-2-4 = `sodium_crypto_shorthash()`) | `Uuid47Transformer.php` | Uuid47TransformerTest (the reference C implementation's vectors) |
| The factories, `MockUuidFactory` and its three anonymous factories; `UuidFactory` and `UlidFactory` are PHP objects (`PhpObject`, of their class) | `Factory/*.php` | UuidFactoryTest, UlidFactoryTest, MockUuidFactoryTest |
| `uuid:generate`, `uuid:inspect`, `ulid:generate`, `ulid:inspect` (feature `console`) | `Command/*.php` | the four command tests |
| symfony/console's `UidValueResolver` (feature `console`; it lives here because this crate depends on console): an `#[Argument]` or `#[Option]` of one of the component's uid classes, from any format (`FORMAT_ALL`), also variadic; the uid as a PHP object (`value::UidValue`, which http-kernel's resolver gives too; with `getDateTime()` for var-dumper's `SymfonyCaster`) | symfony/console `ArgumentResolver/ValueResolver/UidValueResolver.php` | UidValueResolverTest (12 of 12) |
| `UidBundle`, `RemoveUuid47TransformerPass` and `Resources/config/uid.php` (feature `dependency-injection`); the factories and the transformer are PHP objects | `UidBundle.php`, `DependencyInjection/RemoveUuid47TransformerPass.php` | UidBundleTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

`BinaryUtil::hexToDateTime()` reads `U.u?`; the `?` takes the digit of
hundreds of nanoseconds, so the port leaves that digit out and reads
`U.u`.
