# symfony-doctrine-dbal-key-management

Port of `symfony/doctrine-dbal-key-management` v8.2.1 (`ee9140bc`): data keys in a
table, and encrypted column types, on the port of doctrine/dbal.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

- `DataKeyStore` keeps the wrapped data keys in a table. It makes the table when it
  is absent, or adds it to a schema.
- `EncryptedType` wraps another DBAL type: the column has an envelope, and the
  application has the value.
- `dependency_injection` (feature `dependency-injection`) has the constructors of the
  services for `KeyManagementBundle`.

Difference from PHP: the state that puts UUIDs of version 7 in order is one for
each thread.

Tests: `cargo test -p symfony-doctrine-dbal-key-management` (SQLite).
