# symfony-flysystem-key-management

Port of `symfony/flysystem-key-management` v8.2.0 (`af0a08cc`): the local KMS backends,
with their keys in a Flysystem storage.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
sodium+fly://keys.storage/production?ext=.bin
```

- `FlysystemKeyLoader` reads each key once.
- `FlysystemKmsFactory` makes the client from a DSN (`sodium+fly`, `openssl+fly`,
  `sodium-sealed-box+fly`).
- `dependency_injection::RegisterFlysystemStoragesPass` finds the storages of
  `league/flysystem-bundle`.

Difference from PHP: league/flysystem has no port. The trait `FilesystemReader` has
the one method of it that this package calls, and an application implements it for
its storage.

Tests: `cargo test -p symfony-flysystem-key-management`.
